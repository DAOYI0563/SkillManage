use crate::contracts::AnalyzeJob;
use crate::error::{AppError, AppResult};
use crate::infra::db::SqliteRepository;
use crate::infra::llm::LlmService;
use chrono::Utc;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone, Default)]
pub struct JobManager {
    jobs: Arc<RwLock<HashMap<String, AnalyzeJob>>>,
    cancellations: Arc<RwLock<HashMap<String, CancellationToken>>>,
}

impl JobManager {
    pub fn get(&self, id: &str) -> AppResult<AnalyzeJob> {
        self.jobs
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::NotFound("AI 分析任务不存在".into()))
    }

    pub fn cancel(&self, id: &str) -> AppResult<AnalyzeJob> {
        if let Some(token) = self.cancellations.read().get(id) {
            token.cancel();
        }
        self.update(id, |job| {
            if matches!(job.status.as_str(), "queued" | "running") {
                job.status = "cancelling".into();
            }
        })?;
        self.get(id)
    }

    pub fn start(
        &self,
        app: AppHandle,
        repo: SqliteRepository,
        llm: LlmService,
        agent_id: i64,
        refresh: bool,
        concurrency: usize,
    ) -> AppResult<AnalyzeJob> {
        repo.get_agent(agent_id)?;
        let skill_ids = repo
            .list_skills("active", Some(agent_id))?
            .into_iter()
            .filter(|skill| {
                refresh
                    || skill.analyzed_at.is_none()
                    || skill
                        .function_summary_zh
                        .as_deref()
                        .unwrap_or("")
                        .is_empty()
                    || skill.function_category.as_deref().unwrap_or("").is_empty()
            })
            .map(|skill| skill.id)
            .collect::<Vec<_>>();
        let created_at = now();
        let id = Uuid::new_v4().to_string();
        let job = AnalyzeJob {
            id: id.clone(),
            agent_id,
            refresh,
            status: "queued".into(),
            total: skill_ids.len(),
            completed: 0,
            succeeded: 0,
            failed: 0,
            errors: Vec::new(),
            concurrency: concurrency.clamp(1, 32),
            created_at: created_at.clone(),
            updated_at: created_at,
            started_at: None,
            finished_at: None,
        };
        self.jobs.write().insert(id.clone(), job.clone());
        let cancellation = CancellationToken::new();
        self.cancellations
            .write()
            .insert(id.clone(), cancellation.clone());
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            let _ = manager.update(&id, |job| {
                job.status = "running".into();
                job.started_at = Some(now());
            });
            manager.emit(&app, &id);
            let semaphore = Arc::new(Semaphore::new(concurrency.clamp(1, 32)));
            let mut tasks = tokio::task::JoinSet::new();
            for skill_id in skill_ids {
                if cancellation.is_cancelled() {
                    break;
                }
                let permit = semaphore.clone().acquire_owned().await;
                let Ok(permit) = permit else {
                    break;
                };
                let service = llm.clone();
                let token = cancellation.clone();
                tasks.spawn(async move {
                    let _permit = permit;
                    if token.is_cancelled() {
                        return (skill_id, Err(AppError::Internal("cancelled".into())));
                    }
                    (skill_id, service.analyze_skill(skill_id).await.map(|_| ()))
                });
            }
            while let Some(result) = tasks.join_next().await {
                match result {
                    Ok((_, Ok(()))) => {
                        let _ = manager.update(&id, |job| {
                            job.completed += 1;
                            job.succeeded += 1;
                        });
                    }
                    Ok((skill_id, Err(error))) if error.to_string() == "内部错误: cancelled" => {
                        let _ = manager.update(&id, |job| {
                            job.errors.push(format!("skill_id={skill_id}: 已取消"));
                        });
                    }
                    Ok((skill_id, Err(error))) => {
                        let _ = manager.update(&id, |job| {
                            job.completed += 1;
                            job.failed += 1;
                            job.errors.push(format!("skill_id={skill_id}: {error}"));
                        });
                    }
                    Err(error) => {
                        let _ = manager.update(&id, |job| {
                            job.completed += 1;
                            job.failed += 1;
                            job.errors.push(format!("任务异常: {error}"));
                        });
                    }
                }
                manager.emit(&app, &id);
            }
            let cancelled = cancellation.is_cancelled();
            let _ = manager.update(&id, |job| {
                job.status = if cancelled {
                    "cancelled".into()
                } else if job.failed > 0 {
                    "completed_with_errors".into()
                } else {
                    "completed".into()
                };
                job.finished_at = Some(now());
            });
            manager.cancellations.write().remove(&id);
            manager.emit(&app, &id);
        });
        Ok(job)
    }

    fn update(&self, id: &str, change: impl FnOnce(&mut AnalyzeJob)) -> AppResult<()> {
        let mut jobs = self.jobs.write();
        let job = jobs
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound("AI 分析任务不存在".into()))?;
        change(job);
        job.updated_at = now();
        Ok(())
    }

    fn emit(&self, app: &AppHandle, id: &str) {
        if let Ok(job) = self.get(id) {
            let _ = app.emit("analysis-progress", job);
        }
    }
}

fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
