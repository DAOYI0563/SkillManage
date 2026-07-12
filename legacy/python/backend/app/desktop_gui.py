"""SkillManage native desktop GUI (PySide6 / Qt).

Feature-equivalent to the React web UI (frontend/src/main.tsx).
"""

from __future__ import annotations

import json
import logging
import os
import subprocess
import sys
import traceback
from collections import defaultdict
from pathlib import Path
from typing import Any

from PySide6.QtCore import QByteArray, QObject, QPoint, QRunnable, QSettings, QSize, QThreadPool, Qt, Signal, Slot
from PySide6.QtGui import (
    QAction,
    QColor,
    QDesktopServices,
    QFont,
    QGuiApplication,
    QIcon,
    QPalette,
    QScreen,
)
from PySide6.QtWidgets import (
    QAbstractItemView,
    QApplication,
    QCheckBox,
    QComboBox,
    QDialog,
    QDialogButtonBox,
    QFormLayout,
    QFrame,
    QHBoxLayout,
    QHeaderView,
    QLabel,
    QLineEdit,
    QListWidget,
    QListWidgetItem,
    QMainWindow,
    QMenu,
    QMenuBar,
    QMessageBox,
    QProgressBar,
    QPushButton,
    QSpinBox,
    QSplitter,
    QStatusBar,
    QSystemTrayIcon,
    QTableWidget,
    QTableWidgetItem,
    QToolBar,
    QVBoxLayout,
    QWidget,
)

log = logging.getLogger("skillmanage")


# ---------- helpers ---------------------------------------------------------


def _limit_chinese_summary(value: str) -> str:
    """Truncate summary to ~1 sentence / ~90 chars, matching web's limitChineseSummary."""
    import re

    normalized = re.sub(r"\s+", " ", value or "").strip()
    if not normalized:
        return ""
    first = re.match(r"^(.+?[。！？!?])", normalized)
    sentence = first.group(1).strip() if first else normalized
    sentence = sentence[:90].rstrip("，,；;：:、 ")
    if sentence and sentence[-1] not in "。！？!?":
        sentence += "。"
    return sentence


def _category_tone(category: str) -> int:
    categories = [
        "未分类",
        "图像与多媒体生成",
        "文档/PPT/排版",
        "学术论文与研究",
        "代码开发与调试",
        "云服务与基础设施",
        "浏览器与自动化",
        "思维视角与顾问",
        "数据分析与科研工具",
        "Agent/工作流编排",
        "其他",
    ]
    try:
        return categories.index(category)
    except ValueError:
        return sum(ord(c) for c in category) % len(categories)


def _parse_tags(raw: str | None) -> list[str]:
    if not raw:
        return []
    try:
        data = json.loads(raw)
        if isinstance(data, list):
            return [str(x) for x in data]
    except Exception:
        pass
    return []


def _open_path(path: str) -> None:
    """Reveal a path in the OS file explorer."""
    p = Path(path)
    target = str(p if p.is_dir() else p.parent)
    try:
        if sys.platform == "win32":
            subprocess.Popen(["explorer", target])
        elif sys.platform == "darwin":
            subprocess.Popen(["open", target])
        else:
            QDesktopServices.openUrl(Path(target).as_uri())
    except Exception:
        try:
            QDesktopServices.openUrl(Path(target).as_uri())
        except Exception:
            pass


# ---------- worker ----------------------------------------------------------


class WorkerSignals(QObject):
    finished = Signal(object)
    error = Signal(str)


class Worker(QRunnable):
    def __init__(self, fn, *args, **kwargs):
        super().__init__()
        self.fn = fn
        self.args = args
        self.kwargs = kwargs
        self.signals = WorkerSignals()

    @Slot()
    def run(self) -> None:
        try:
            result = self.fn(*self.args, **self.kwargs)
        except Exception as exc:  # noqa: BLE001
            self.signals.error.emit(str(exc))
            return
        self.signals.finished.emit(result)


# ---------- dialogs --------------------------------------------------------


class LlmConfigDialog(QDialog):
    def __init__(self, parent: QWidget | None, config: dict[str, Any]):
        super().__init__(parent)
        self.setWindowTitle("LLM 配置")
        self.setMinimumWidth(480)
        layout = QFormLayout(self)

        self.status_dot = QLabel("● 未配置")
        if config.get("configured"):
            self.status_dot.setText("● 已连接")
            self.status_dot.setStyleSheet("color:#16a34a;font-weight:600;")
        else:
            self.status_dot.setStyleSheet("color:#dc2626;font-weight:600;")

        header = QHBoxLayout()
        header.addWidget(QLabel("<b>LLM 配置</b>"))
        header.addStretch()
        header.addWidget(self.status_dot)
        wrapper = QWidget()
        wrapper.setLayout(header)
        layout.addRow(wrapper)

        self.base_url = QLineEdit(config.get("base_url") or "")
        self.base_url.setPlaceholderText("https://api.example.com/v1")
        self.api_key = QLineEdit(config.get("api_key") or "")
        self.api_key.setEchoMode(QLineEdit.EchoMode.Password)
        self.api_key.setPlaceholderText("API Key")
        self.model = QLineEdit(config.get("model") or "")
        self.model.setPlaceholderText("gpt-4.1-mini")

        timing_row = QHBoxLayout()
        self.timeout = QSpinBox()
        self.timeout.setRange(1, 600)
        self.timeout.setValue(int(config.get("timeout") or 60))
        self.concurrency = QSpinBox()
        self.concurrency.setRange(1, 64)
        self.concurrency.setValue(int(config.get("concurrency") or 5))
        left = QVBoxLayout()
        left.addWidget(QLabel("超时(秒)"))
        left.addWidget(self.timeout)
        right = QVBoxLayout()
        right.addWidget(QLabel("并发"))
        right.addWidget(self.concurrency)
        timing_row.addLayout(left)
        timing_row.addLayout(right)
        timing_wrap = QWidget()
        timing_wrap.setLayout(timing_row)

        layout.addRow("Base URL", self.base_url)
        layout.addRow("API Key", self.api_key)
        layout.addRow("模型", self.model)
        layout.addRow("超时 / 并发", timing_wrap)

        hint = QLabel("配置后可批量生成中文总结与分类。未配置时 AI 分析功能禁用。")
        hint.setStyleSheet("color:#64748b;font-size:12px;")
        layout.addRow(hint)

        buttons = QDialogButtonBox(
            QDialogButtonBox.StandardButton.Save | QDialogButtonBox.StandardButton.Cancel
        )
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)
        layout.addRow(buttons)

    def payload(self) -> dict[str, Any]:
        return {
            "base_url": self.base_url.text().strip(),
            "api_key": self.api_key.text().strip(),
            "model": self.model.text().strip(),
            "timeout": self.timeout.value(),
            "concurrency": self.concurrency.value(),
        }


class AddAgentDialog(QDialog):
    def __init__(self, parent: QWidget | None = None):
        super().__init__(parent)
        self.setWindowTitle("添加 Agent")
        self.setMinimumWidth(520)
        layout = QFormLayout(self)
        self.name = QLineEdit()
        self.name.setPlaceholderText("例如 Gemini")
        self.path = QLineEdit()
        self.path.setPlaceholderText(r"C:\Users\you\.claude\skills")
        browse = QPushButton("浏览…")
        browse.clicked.connect(self._browse)
        path_row = QHBoxLayout()
        path_row.addWidget(self.path, 1)
        path_row.addWidget(browse)
        path_wrap = QWidget()
        path_wrap.setLayout(path_row)
        layout.addRow("名称", self.name)
        layout.addRow("Skills 路径", path_wrap)
        layout.addRow(QLabel("<span style='color:#64748b;font-size:12px;'>扫描该目录以发现 Agent 的 Skills</span>"))
        buttons = QDialogButtonBox(
            QDialogButtonBox.StandardButton.Ok | QDialogButtonBox.StandardButton.Cancel
        )
        buttons.accepted.connect(self._on_accept)
        buttons.rejected.connect(self.reject)
        layout.addRow(buttons)

    def _on_accept(self) -> None:
        if not self.name.text().strip() or not self.path.text().strip():
            QMessageBox.warning(self, "提示", "请填写名称和路径")
            return
        self.accept()

    def _browse(self) -> None:
        from PySide6.QtWidgets import QFileDialog

        directory = QFileDialog.getExistingDirectory(
            self, "选择 skills 目录", self.path.text() or str(Path.home())
        )
        if directory:
            self.path.setText(directory)

    def values(self) -> tuple[str, str]:
        return self.name.text().strip(), self.path.text().strip()


class SkillDetailDialog(QDialog):
    """Double-click a row → opens this. Shows per-agent breakdown with enable/toggle/delete."""

    request_toggle = Signal(int, str)  # skill_id, new_status
    request_enable = Signal(int, int)  # source_skill_id, target_agent_id
    request_delete = Signal(int)

    def __init__(
        self,
        parent: QWidget | None,
        group: dict[str, Any],
        agents: list[dict[str, Any]],
    ):
        super().__init__(parent)
        self.group = group
        self.agents = agents
        self.setWindowTitle(group.get("name") or "")
        self.setMinimumSize(720, 420)

        layout = QVBoxLayout(self)

        # summary + category
        head = QHBoxLayout()
        self.cat = QLabel(group.get("category") or "未分类")
        self.cat.setStyleSheet(
            "background:#e0e7ff;color:#3730a3;padding:3px 10px;border-radius:999px;font-weight:600;"
        )
        head.addWidget(self.cat)
        head.addStretch(1)
        layout.addLayout(head)

        summary = group.get("summary") or "尚未 AI 总结。点击「AI分析」后展示一句中文功能介绍。"
        summary_label = QLabel(f"<b>{group.get('name')}</b>")
        summary_label.setWordWrap(True)
        layout.addWidget(summary_label)
        layout.addWidget(QLabel(summary))

        # per-agent table
        self.table = QTableWidget(0, 4)
        self.table.setHorizontalHeaderLabels(["Agent", "状态", "路径", "操作"])
        self.table.setEditTriggers(QAbstractItemView.EditTrigger.NoEditTriggers)
        self.table.verticalHeader().setVisible(False)
        self.table.setAlternatingRowColors(True)
        hdr = self.table.horizontalHeader()
        hdr.setSectionResizeMode(0, QHeaderView.ResizeMode.ResizeToContents)
        hdr.setSectionResizeMode(1, QHeaderView.ResizeMode.ResizeToContents)
        hdr.setSectionResizeMode(2, QHeaderView.ResizeMode.Stretch)
        hdr.setSectionResizeMode(3, QHeaderView.ResizeMode.ResizeToContents)

        for agent in self.agents:
            row = self.table.rowCount()
            self.table.insertRow(row)
            self.table.setItem(row, 0, QTableWidgetItem(agent.get("name") or ""))
            item = next((i for i in group["items"] if i.get("agent_id") == agent["id"]), None)
            path = item.get("path") if item else ""
            self.table.setItem(row, 2, QTableWidgetItem(path))
            if item is None:
                self.table.setItem(row, 1, QTableWidgetItem("未安装"))
                enable_btn = QPushButton("复制并启用")
                enable_btn.clicked.connect(lambda _a=agent, _g=group: self.request_enable.emit(_g["items"][0]["id"], _a["id"]))
                self.table.setCellWidget(row, 3, enable_btn)
            else:
                status = "使用中" if item.get("status") == "active" else "未使用"
                self.table.setItem(row, 1, QTableWidgetItem(status))
                btns = QWidget()
                btns_layout = QHBoxLayout(btns)
                btns_layout.setContentsMargins(2, 2, 2, 2)
                if item.get("status") == "active":
                    toggle = QPushButton("熄灭")
                    toggle.clicked.connect(lambda _i=item: self.request_toggle.emit(int(_i["id"]), "inactive"))
                else:
                    toggle = QPushButton("点亮")
                    toggle.clicked.connect(lambda _i=item: self.request_toggle.emit(int(_i["id"]), "active"))
                delete = QPushButton("删除")
                delete.setStyleSheet("color:#dc2626;")
                delete.clicked.connect(lambda _i=item: self.request_delete.emit(int(_i["id"])))
                reveal = QPushButton("打开目录")
                reveal.clicked.connect(lambda _p=path: _open_path(_p))
                btns_layout.addWidget(toggle)
                btns_layout.addWidget(reveal)
                btns_layout.addWidget(delete)
                btns.setLayout(btns_layout)
                self.table.setCellWidget(row, 3, btns)
        self.table.resizeRowsToContents()
        layout.addWidget(self.table)

        # tags
        tags: list[str] = []
        for item in group["items"]:
            tags.extend(_parse_tags(item.get("function_tags")))
        if tags:
            tag_row = QHBoxLayout()
            tag_row.addWidget(QLabel("<b>标签：</b>"))
            for tag in tags[:8]:
                lbl = QLabel(tag)
                lbl.setStyleSheet(
                    "background:#f1f5f9;color:#334155;padding:2px 8px;border-radius:6px;margin-right:4px;"
                )
                tag_row.addWidget(lbl)
            tag_row.addStretch(1)
            wrap = QWidget()
            wrap.setLayout(tag_row)
            layout.addWidget(wrap)

        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Close)
        buttons.rejected.connect(self.reject)
        layout.addWidget(buttons)


# ---------- agent icon widget inside table ---------------------------------


class AgentIconRow(QWidget):
    """One row of clickable agent icons for a single skill group.

    Emits ``icon_clicked(group, agent, item_or_None)`` for each icon click.
    """

    icon_clicked = Signal(dict, dict, object)

    def __init__(
        self,
        parent: QWidget | None,
        group: dict[str, Any],
        agents: list[dict[str, Any]],
    ):
        super().__init__(parent)
        self.group = group
        self.agents = agents
        layout = QHBoxLayout(self)
        layout.setContentsMargins(4, 2, 4, 2)
        layout.setSpacing(4)
        self.setLayout(layout)

        tone_palette = ["#8b5cf6", "#3b82f6", "#06b6d4", "#f97316", "#ec4899"]

        for agent in agents:
            item = next((i for i in group["items"] if i.get("agent_id") == agent["id"]), None)
            active = item is not None and item.get("status") == "active"
            missing = item is None

            label = agent.get("name") or "?"
            if len(label) >= 2:
                label = label[:2]

            btn = QPushButton(label)
            btn.setFixedSize(30, 22)
            btn.setCursor(Qt.CursorShape.PointingHandCursor)
            tone = tone_palette[_category_tone(agent.get("name") or "") % len(tone_palette)]
            if missing:
                btn.setStyleSheet(
                    "QPushButton{background:transparent;color:#94a3b8;border:1px dashed #cbd5e1;"
                    "border-radius:6px;font-size:11px;}"
                    "QPushButton:hover{background:#f1f5f9;}"
                )
            elif active:
                btn.setStyleSheet(
                    f"QPushButton{{background:{tone};color:#fff;border-radius:6px;"
                    f"font-size:11px;font-weight:600;}}"
                )
            else:
                btn.setStyleSheet(
                    "QPushButton{background:#f1f5f9;color:#64748b;border:1px solid #e2e8f0;"
                    "border-radius:6px;font-size:11px;}"
                    "QPushButton:hover{background:#e2e8f0;}"
                )

            if missing:
                btn.setToolTip(f"{agent['name']}：未安装，点击复制并启用")
            else:
                state = "使用中，点击设为暂不使用" if active else "暂不使用，点击点亮"
                btn.setToolTip(f"{agent['name']}：{state}")

            def _click(_g=group, _a=agent, _i=item):
                self.icon_clicked.emit(_g, _a, _i)

            btn.clicked.connect(_click)
            layout.addWidget(btn)
        layout.addStretch(1)


# ---------- table with agent-icon column -----------------------------------


class SkillTable(QTableWidget):
    """Skills table with checkboxes, agent icons, per-row actions."""

    agent_icon_clicked = Signal(dict, dict, object)  # group, agent, item-or-None
    open_details = Signal(dict)  # group
    analyze_clicked = Signal(dict)  # group
    delete_clicked = Signal(dict)  # group
    selection_changed = Signal()

    def __init__(self, parent: QWidget | None = None):
        super().__init__(parent)
        self.groups: list[dict[str, Any]] = []
        self.agents: list[dict[str, Any]] = []
        self._checked: set[str] = set()
        self.setSelectionBehavior(QAbstractItemView.SelectionBehavior.SelectRows)
        self.setSelectionMode(QAbstractItemView.SelectionMode.ExtendedSelection)
        self.setEditTriggers(QAbstractItemView.EditTrigger.NoEditTriggers)
        self.setAlternatingRowColors(True)
        self.verticalHeader().setVisible(False)
        self.doubleClicked.connect(self._on_double_clicked)
        self.itemChanged.connect(self._on_item_changed)
        hdr = self.horizontalHeader()
        hdr.setSectionResizeMode(QHeaderView.ResizeMode.Interactive)

    def setup_columns(self, agents: list[dict[str, Any]]) -> None:
        self.agents = agents
        headers = ["", "Skill", "分类", "Agents", "中文总结", "标签", "操作"]
        self.setColumnCount(len(headers))
        self.setHorizontalHeaderLabels(headers)
        hdr = self.horizontalHeader()
        for i, mode in enumerate(
            [
                QHeaderView.ResizeMode.ResizeToContents,
                QHeaderView.ResizeMode.Interactive,
                QHeaderView.ResizeMode.Interactive,
                QHeaderView.ResizeMode.Interactive,
                QHeaderView.ResizeMode.Stretch,
                QHeaderView.ResizeMode.Interactive,
                QHeaderView.ResizeMode.ResizeToContents,
            ]
        ):
            hdr.setSectionResizeMode(i, mode)
        self.setColumnWidth(1, 180)
        self.setColumnWidth(2, 140)
        self.setColumnWidth(3, max(160, 60 * max(1, len(agents))))
        self.setColumnWidth(5, 160)

    def repopulate(self, groups: list[dict[str, Any]]) -> None:
        """Rebuild rows, preserving prior selections (selectedKeys semantics)."""
        self.groups = groups
        self.blockSignals(True)
        self.setRowCount(0)
        for group in groups:
            # honour prior selection when rebuilding rows
            if group["key"] in self._checked:
                group["_force_checked"] = True
            self._insert_row(group)
        self.resizeRowsToContents()
        self.blockSignals(False)
        self.selection_changed.emit()

    def _insert_row(self, group: dict[str, Any]) -> None:
        row = self.rowCount()
        self.insertRow(row)

        check = QTableWidgetItem()
        check.setFlags(
            Qt.ItemFlag.ItemIsUserCheckable
            | Qt.ItemFlag.ItemIsEnabled
            | Qt.ItemFlag.ItemIsSelectable
        )
        checked = group.pop("_force_checked", False) or group["key"] in self._checked
        check.setCheckState(Qt.CheckState.Checked if checked else Qt.CheckState.Unchecked)
        check.setData(Qt.ItemDataRole.UserRole, group["key"])
        self.setItem(row, 0, check)

        self.setItem(row, 1, QTableWidgetItem(group.get("name") or ""))
        self.setItem(row, 2, QTableWidgetItem(group.get("category") or "未分类"))

        wrapper = QWidget()
        wrapper_layout = QHBoxLayout(wrapper)
        wrapper_layout.setContentsMargins(0, 0, 0, 0)
        icon_row = AgentIconRow(wrapper, group, self.agents)
        icon_row.icon_clicked.connect(self.agent_icon_clicked)
        wrapper_layout.addWidget(icon_row)
        wrapper_layout.addStretch(1)
        self.setCellWidget(row, 3, wrapper)

        summary = _limit_chinese_summary(group.get("summary") or "")
        summary_item = QTableWidgetItem(summary or "尚未生成 AI 总结。点击「AI分析」或批量分析后展示。")
        self.setItem(row, 4, summary_item)

        tags = []
        for item in group["items"]:
            tags.extend(_parse_tags(item.get("function_tags")))
        self.setItem(row, 5, QTableWidgetItem("、".join(tags)))

        actions = QWidget()
        actions_layout = QHBoxLayout(actions)
        actions_layout.setContentsMargins(2, 2, 2, 2)
        ai_btn = QPushButton("✦分析")
        ai_btn.clicked.connect(lambda _g=group: self.analyze_clicked.emit(_g))
        del_btn = QPushButton("删除")
        del_btn.setStyleSheet("color:#dc2626;")
        del_btn.clicked.connect(lambda _g=group: self.delete_clicked.emit(_g))
        actions_layout.addWidget(ai_btn)
        actions_layout.addWidget(del_btn)
        actions.setLayout(actions_layout)
        self.setCellWidget(row, 6, actions)

    def _on_double_clicked(self, index) -> None:
        row = index.row()
        if 0 <= row < len(self.groups):
            self.open_details.emit(self.groups[row])

    def selected_groups(self) -> list[dict[str, Any]]:
        """Mirror web's checkboxes → selectedKeys; also honours highlighted rows."""
        keys: set[str] = set()
        for row in range(self.rowCount()):
            item = self.item(row, 0)
            if item is None:
                continue
            if item.checkState() == Qt.CheckState.Checked:
                keys.add(item.data(Qt.ItemDataRole.UserRole))
        for idx in self.selectionModel().selectedRows():
            item = self.item(idx.row(), 0)
            if item is not None:
                keys.add(item.data(Qt.ItemDataRole.UserRole))
        return [g for g in self.groups if g["key"] in keys]

    def set_all_visible_checked(self, checked: bool) -> None:
        self.blockSignals(True)
        for row in range(self.rowCount()):
            item = self.item(row, 0)
            if item is None:
                continue
            item.setCheckState(
                Qt.CheckState.Checked if checked else Qt.CheckState.Unchecked
            )
        # keep _checked in sync for cross-filter preservation
        if checked:
            self._checked = {g["key"] for g in self.groups}
        else:
            self._checked = set()
        self.blockSignals(False)
        self.selection_changed.emit()

    def _is_row_checked(self, key: str) -> bool:
        for row in range(self.rowCount()):
            item = self.item(row, 0)
            if item is None:
                continue
            if item.data(Qt.ItemDataRole.UserRole) == key:
                return item.checkState() == Qt.CheckState.Checked
        return False

    def _on_item_changed(self, item: QTableWidgetItem) -> None:
        # keep the selection set synced with checkbox state
        if item.column() != 0:
            self.selection_changed.emit()
            return
        key = item.data(Qt.ItemDataRole.UserRole)
        if item.checkState() == Qt.CheckState.Checked:
            self._checked.add(key)
        else:
            self._checked.discard(key)
        self.selection_changed.emit()


# ---------- main window ----------------------------------------------------


class MainWindow(QMainWindow):
    _instance: "MainWindow | None" = None

    def __init__(self) -> None:
        super().__init__()
        self.setWindowTitle("SkillManage")
        self.resize(1320, 820)
        self.setMinimumSize(1000, 640)
        self.pool = QThreadPool.globalInstance()

        self.agents: list[dict[str, Any]] = []
        self.skills: list[dict[str, Any]] = []
        self.llm_config: dict[str, Any] = {}
        self.selected_agent_id: int | None = None
        self.groups: list[dict[str, Any]] = []
        self._checked_keys: set[str] = set()
        self._notices: list[str] = []
        self._busy = False

        self._restore_settings()
        self._build_ui()
        self._build_menu()
        self._build_toolbar()
        self._build_tray()
        self.reload_all()

    # ---------- settings ----------------------------------------------------

    def _settings(self) -> QSettings:
        return QSettings("SkillManage", "SkillManage")

    def _restore_settings(self) -> None:
        s = self._settings()
        state = s.value("window/state")
        if isinstance(state, QByteArray):
            try:
                self.restoreState(state)
            except Exception:
                pass

    def closeEvent(self, event) -> None:  # noqa: N802 — Qt override
        s = self._settings()
        try:
            s.setValue("window/state", self.saveState())
        except Exception:
            pass
        if hasattr(self, "tray"):
            self.tray.hide()
        super().closeEvent(event)

    # ---------- ui ----------------------------------------------------------

    def _build_ui(self) -> None:
        root = QWidget()
        self.setCentralWidget(root)
        layout = QHBoxLayout(root)
        layout.setContentsMargins(10, 10, 10, 10)
        layout.setSpacing(10)

        splitter = QSplitter(Qt.Orientation.Horizontal)
        layout.addWidget(splitter)

        # left sidebar
        left = QFrame()
        left.setObjectName("sidebar")
        left.setMinimumWidth(280)
        left.setMaximumWidth(360)
        lv = QVBoxLayout(left)

        # brand
        brand_row = QHBoxLayout()
        logo = QLabel("SM")
        logo.setObjectName("logo")
        brand_row.addWidget(logo)
        titles = QVBoxLayout()
        t1 = QLabel("SkillManage")
        t1.setObjectName("brand")
        t2 = QLabel("按 Skill 管理，按功能分类展示")
        t2.setObjectName("muted")
        titles.addWidget(t1)
        titles.addWidget(t2)
        brand_row.addLayout(titles, 1)
        lv.addLayout(brand_row)

        # add agent panel
        add_box = QFrame()
        add_box.setObjectName("panel")
        add_layout = QVBoxLayout(add_box)
        add_head = QHBoxLayout()
        add_head.addWidget(QLabel("<b>添加 Agent 路径</b>"))
        self.btn_add_agent = QPushButton("＋ 添加")
        add_head.addWidget(self.btn_add_agent)
        add_layout.addLayout(add_head)
        self.new_agent_name = QLineEdit()
        self.new_agent_name.setPlaceholderText("Agent 名称，例如 Gemini")
        self.new_agent_path = QLineEdit()
        self.new_agent_path.setPlaceholderText(r"C:\Users\you\.claude\skills")
        add_layout.addWidget(self.new_agent_name)
        add_layout.addWidget(self.new_agent_path)
        hint = QLabel("扫描该目录以发现 Agent 的 Skills")
        hint.setObjectName("muted")
        add_layout.addWidget(hint)
        lv.addWidget(add_box)

        # LLM panel
        llm_box = QFrame()
        llm_box.setObjectName("panel")
        llm_layout = QVBoxLayout(llm_box)
        llm_head = QHBoxLayout()
        llm_head.addWidget(QLabel("<b>LLM 配置</b>"))
        self.llm_status = QLabel("未配置")
        self.llm_status.setObjectName("warn")
        llm_head.addWidget(self.llm_status)
        llm_head.addStretch()
        self.btn_llm = QPushButton("配置…")
        llm_head.addWidget(self.btn_llm)
        llm_layout.addLayout(llm_head)
        self.llm_summary = QLabel("默认未配置：普通扫描/删除/分类浏览仍可用，但 AI 分析按钮会禁用。")
        self.llm_summary.setWordWrap(True)
        self.llm_summary.setObjectName("muted")
        llm_layout.addWidget(self.llm_summary)
        lv.addWidget(llm_box)

        # agent list
        lv.addWidget(QLabel("<b>Agents</b>"))
        self.agent_list = QListWidget()
        self.agent_list.itemSelectionChanged.connect(self._on_agent_selected)
        lv.addWidget(self.agent_list, 1)

        bottom_row = QHBoxLayout()
        self.btn_del_agent = QPushButton("移除配置")
        bottom_row.addStretch()
        bottom_row.addWidget(self.btn_del_agent)
        lv.addLayout(bottom_row)

        # right content
        right = QFrame()
        rv = QVBoxLayout(right)

        # heading
        heading = QHBoxLayout()
        self.heading_title = QLabel("全部 Skills")
        self.heading_title.setObjectName("heading_title")
        heading.addWidget(self.heading_title, 1)
        rv.addLayout(heading)
        self.heading_desc = QLabel("按功能分类展示；Agent 图标点亮表示使用，变暗表示暂不使用。")
        self.heading_desc.setObjectName("muted")
        rv.addWidget(self.heading_desc)

        # notices stack
        self.notice_box = QWidget()
        self.notice_layout = QVBoxLayout(self.notice_box)
        self.notice_layout.setSpacing(2)
        self.notice_box.hide()
        rv.addWidget(self.notice_box)

        # toolbar
        filter_row = QHBoxLayout()
        self.search = QLineEdit()
        self.search.setPlaceholderText("搜索 skill / 中文总结 / agent")
        self.search.textChanged.connect(self.apply_filters)
        self.category = QComboBox()
        filter_row.addWidget(self.search, 1)
        filter_row.addWidget(QLabel("分类:"))
        filter_row.addWidget(self.category)
        rv.addLayout(filter_row)

        # meta
        self.meta = QLabel("共 0 个 skill")
        self.meta.setObjectName("muted")
        rv.addWidget(self.meta)

        # table
        self.table = SkillTable()
        rv.addWidget(self.table, 1)

        # batch bar
        batch = QHBoxLayout()
        self.batch_count = QLabel("已选择 0 项")
        self.batch_count.setObjectName("muted")
        batch.addWidget(self.batch_count)
        batch.addStretch(1)
        self.btn_select_visible = QPushButton("选择当前结果")
        self.btn_toggle_select = QPushButton("取消选择")
        self.btn_clear_select = QPushButton("清空选择")
        self.btn_batch_analyze = QPushButton("✦ 批量 AI 分析")
        self.btn_batch_light = QPushButton("▷ 批量点亮")
        self.btn_batch_dim = QPushButton("Ⅱ 批量熄灭")
        self.btn_batch_delete = QPushButton("⌫ 批量删除")
        self.btn_batch_delete.setObjectName("danger_text")
        for b in (
            self.btn_select_visible,
            self.btn_toggle_select,
            self.btn_clear_select,
            self.btn_batch_analyze,
            self.btn_batch_light,
            self.btn_batch_dim,
            self.btn_batch_delete,
        ):
            batch.addWidget(b)
        rv.addLayout(batch)

        # signals
        self.btn_add_agent.clicked.connect(self.add_agent)
        self.btn_del_agent.clicked.connect(self.delete_selected_agent)
        self.btn_llm.clicked.connect(self.edit_llm_config)
        self.btn_select_visible.clicked.connect(lambda: self.table.set_all_visible_checked(True))
        self.btn_toggle_select.clicked.connect(self._toggle_visible_selection)
        self.btn_clear_select.clicked.connect(lambda: self.table.set_all_visible_checked(False))
        self.btn_batch_analyze.clicked.connect(lambda: self.analyze_selected())
        self.btn_batch_light.clicked.connect(lambda: self.set_selected_status("active"))
        self.btn_batch_dim.clicked.connect(lambda: self.set_selected_status("inactive"))
        self.btn_batch_delete.clicked.connect(self.delete_selected)
        self.table.agent_icon_clicked.connect(self._on_agent_icon_clicked)
        self.table.open_details.connect(self._open_details)
        self.table.analyze_clicked.connect(lambda g: self._analyze_groups([g]))
        self.table.delete_clicked.connect(lambda g: self._delete_groups([g]))
        self.table.selection_changed.connect(self._refresh_batch_count)

        splitter.addWidget(left)
        splitter.addWidget(right)
        splitter.setStretchFactor(0, 0)
        splitter.setStretchFactor(1, 1)
        splitter.setSizes([320, 980])

        # status bar
        self.setStatusBar(QStatusBar())
        self.progress = QProgressBar()
        self.progress.setMaximumWidth(180)
        self.progress.setRange(0, 0)
        self.progress.hide()
        self.statusBar().addPermanentWidget(self.progress)

    def _build_menu(self) -> None:
        mb = self.menuBar()
        file_menu = mb.addMenu("文件")
        a_reload = QAction("刷新", self)
        a_reload.triggered.connect(self.reload_all)
        a_quit = QAction("退出", self)
        a_quit.triggered.connect(self.close)
        file_menu.addAction(a_reload)
        file_menu.addSeparator()
        file_menu.addAction(a_quit)

        tools = mb.addMenu("工具")
        a_sync = QAction("☁ 同步全部", self)
        a_sync.triggered.connect(self.sync_all)
        a_ai = QAction("✦ AI 分析", self)
        a_ai.triggered.connect(lambda: self.analyze_all(False))
        a_ai_r = QAction("重新 AI 分析", self)
        a_ai_r.triggered.connect(lambda: self.analyze_all(True))
        a_llm = QAction("LLM 配置…", self)
        a_llm.triggered.connect(self.edit_llm_config)
        tools.addAction(a_sync)
        tools.addAction(a_ai)
        tools.addAction(a_ai_r)
        tools.addSeparator()
        tools.addAction(a_llm)

        win = mb.addMenu("窗口")
        a_restore = QAction("显示主窗口", self)
        a_restore.triggered.connect(self._restore_from_tray)
        win.addAction(a_restore)
        win.addSeparator()
        a_min = QAction("最小化到托盘", self)
        a_min.triggered.connect(self._minimize_to_tray)
        win.addAction(a_min)

        help_menu = mb.addMenu("帮助")
        a_about = QAction("关于", self)
        a_about.triggered.connect(self.show_about)
        help_menu.addAction(a_about)

    def _build_toolbar(self) -> None:
        tb = QToolBar("主工具栏")
        tb.setMovable(False)
        self.addToolBar(tb)
        tb.addAction("↻ 刷新", self.reload_all)
        tb.addAction("☁ 同步", self.sync_all)
        tb.addAction("✦ AI 分析", lambda: self.analyze_all(False))
        tb.addAction("重新分析", lambda: self.analyze_all(True))
        tb.addSeparator()
        tb.addAction("LLM 配置", self.edit_llm_config)

    def _build_tray(self) -> None:
        icon_candidates = [
            Path(sys.executable).resolve().parent / "icon.ico",
            Path(__file__).resolve().parent / "icon.ico",
            Path(__file__).resolve().parents[1] / "desktop" / "icon.ico",
            Path(__file__).resolve().parents[1] / "icon.ico",
        ]
        icon: QIcon | None = None
        for c in icon_candidates:
            if c.is_file():
                icon = QIcon(str(c))
                break
        if icon is None:
            icon = QApplication.style().standardIcon(
                QApplication.style().StandardPixmap.SP_ComputerIcon
            )
        self.tray = QSystemTrayIcon(icon, self)
        menu = QMenu()
        menu.addAction("显示主窗口", self._restore_from_tray)
        menu.addAction("同步", self.sync_all)
        menu.addSeparator()
        menu.addAction("退出", self.close)
        self.tray.setContextMenu(menu)
        self.tray.activated.connect(self._on_tray_activated)
        self.tray.show()

    def _on_tray_activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
        if reason == QSystemTrayIcon.ActivationReason.DoubleClick:
            self._restore_from_tray()

    def _restore_from_tray(self) -> None:
        self.showNormal()
        self.activateWindow()
        self.raise_()

    def _minimize_to_tray(self) -> None:
        self.hide()
        self.tray.showMessage(
            "SkillManage",
            "已最小化到系统托盘，双击图标还原。",
            QSystemTrayIcon.MessageIcon.Information,
            2500,
        )

    def show_about(self) -> None:
        QMessageBox.about(
            self,
            "关于 SkillManage",
            "<b>SkillManage</b> — 本地 Agent Skill 管理器<br><br>"
            "原生桌面版（Qt / PySide6）<br>"
            "管理 Codex / Claude / OpenCode 等本地 skills。<br><br>"
            "数据目录：<code>%LOCALAPPDATA%\\SkillManage</code>",
        )

    # ---------- notices -----------------------------------------------------

    def _push_notice(self, text: str, level: str = "success") -> None:
        self._notices.append((level, text))
        self._render_notices()

    def _clear_notices(self) -> None:
        self._notices.clear()
        self._render_notices()

    def _render_notices(self) -> None:
        # clear existing
        while self.notice_layout.count():
            item = self.notice_layout.takeAt(0)
            w = item.widget()
            if w is not None:
                w.deleteLater()
        for level, text in self._notices[-3:]:
            lbl = QLabel(text)
            if level == "error":
                lbl.setObjectName("notice_error")
                lbl.setStyleSheet(
                    "background:#fef2f2;color:#b91c1c;padding:8px 12px;border-radius:8px;border-left:4px solid #dc2626;"
                )
            else:
                lbl.setObjectName("notice_success")
                lbl.setStyleSheet(
                    "background:#f0fdf4;color:#15803d;padding:8px 12px;border-radius:8px;border-left:4px solid #16a34a;"
                )
            self.notice_layout.addWidget(lbl)
        self.notice_box.setVisible(bool(self._notices))

    # ---------- busy ---------------------------------------------------------

    def set_busy(self, busy: bool, message: str = "") -> None:
        self._busy = busy
        self.progress.setVisible(busy)
        if message:
            self.statusBar().showMessage(message)

    def run_bg(self, fn, on_ok, message: str = "") -> None:
        if self._busy:
            return
        self.set_busy(True, message)
        worker = Worker(fn)
        worker.signals.finished.connect(lambda res: self._bg_ok(on_ok, res))
        worker.signals.error.connect(self._bg_err)
        self.pool.start(worker)

    def _bg_ok(self, on_ok, result) -> None:
        self.set_busy(False)
        try:
            on_ok(result)
        except Exception as exc:  # noqa: BLE001
            QMessageBox.critical(self, "错误", str(exc))

    def _bg_err(self, message: str) -> None:
        self.set_busy(False)
        self.statusBar().showMessage("出错")
        QMessageBox.critical(self, "错误", message)

    # ---------- data ---------------------------------------------------------

    def reload_all(self) -> None:
        from app import services

        def task():
            services.bootstrap()
            return services.list_agents(), services.list_skills("all"), services.get_llm_config(include_secret=True)

        self.run_bg(task, self._apply_data, "加载中…")

    def _apply_data(self, payload) -> None:
        agents, skills, llm = payload
        self.agents = agents
        self.skills = skills
        self.llm_config = llm
        self._render_agents()
        self._render_llm()
        self.apply_filters()
        self.statusBar().showMessage(
            f"已加载 {len(agents)} 个 Agent，{len(skills)} 条 skill 记录", 5000
        )

    def _render_llm(self) -> None:
        cfg = self.llm_config or {}
        if cfg.get("configured"):
            self.llm_status.setText("已连接")
            self.llm_status.setObjectName("ok")
            self.llm_status.setStyleSheet("color:#16a34a;font-weight:600;")
            self.llm_summary.setText(f"当前：{cfg.get('model')} · 并发 {cfg.get('concurrency')}")
        else:
            self.llm_status.setText("未配置")
            self.llm_status.setObjectName("warn")
            self.llm_status.setStyleSheet("color:#dc2626;font-weight:600;")
            self.llm_summary.setText("配置后可批量生成中文总结与分类。未配置时 AI 分析功能禁用。")

    def _render_agents(self) -> None:
        # compute per-agent active counters
        counts: dict[int, int] = defaultdict(int)
        for s in self.skills:
            if s.get("status") == "active":
                counts[s.get("agent_id")] += 1

        prev = self.selected_agent_id
        self.agent_list.blockSignals(True)
        self.agent_list.clear()
        all_item = QListWidgetItem("全部 Agents")
        all_item.setData(Qt.ItemDataRole.UserRole, None)
        total_active = sum(1 for s in self.skills if s.get("status") == "active")
        all_item.setText(f"全部 Agents  ({total_active} active skills)")
        self.agent_list.addItem(all_item)

        selected_row = 0
        for idx, agent in enumerate(self.agents, start=1):
            active_count = counts.get(agent["id"], agent.get("skill_count", 0))
            item = QListWidgetItem(f"{agent['name']}  ({active_count})")
            item.setData(Qt.ItemDataRole.UserRole, agent["id"])
            item.setToolTip(agent.get("skills_path") or "")
            self.agent_list.addItem(item)
            if prev is not None and agent["id"] == prev:
                selected_row = idx
        # auto-reset if agent disappeared
        if prev is not None and not any(a["id"] == prev for a in self.agents):
            selected_row = 0
        self.agent_list.setCurrentRow(selected_row)
        self.selected_agent_id = (
            self.agent_list.item(selected_row).data(Qt.ItemDataRole.UserRole)
            if self.agent_list.count()
            else None
        )
        self.agent_list.blockSignals(False)

    def _on_agent_selected(self) -> None:
        items = self.agent_list.selectedItems()
        if not items:
            return
        self.selected_agent_id = items[0].data(Qt.ItemDataRole.UserRole)
        title = items[0].text().split("  (")[0] if items else ""
        # reset selection on filter change (matches web's clearSelection on agent switch)
        self._checked_keys = set()
        self.table.set_all_visible_checked(False)
        if self.selected_agent_id is None:
            self.heading_title.setText("全部 Skills")
            self.heading_desc.setText("按功能分类展示；Agent 图标点亮表示使用，变暗表示暂不使用。")
        else:
            self.heading_title.setText(f"{title} Skills")
            self.heading_desc.setText(
                f"当前只显示 {title} 的 skills；点击左侧“全部 Agents”恢复全局视图。"
            )
        self.apply_filters()

    def _toggle_visible_selection(self) -> None:
        visible = {g["key"] for g in self.groups}
        all_selected = visible and visible.issubset(self.table._checked)
        self.table.set_all_visible_checked(not all_selected)

    # ---------- filters ------------------------------------------------------

    def apply_filters(self) -> None:
        from app import services

        skills = list(self.skills)
        if self.selected_agent_id is not None:
            skills = [s for s in skills if s.get("agent_id") == self.selected_agent_id]
        groups = services.group_skills(skills)

        categories = sorted({g["category"] for g in groups})
        current = self.category.currentData()
        self.category.blockSignals(True)
        self.category.clear()
        self.category.addItem("全部分类", "all")
        for c in categories:
            self.category.addItem(c, c)
        idx = 0
        for i in range(self.category.count()):
            if self.category.itemData(i) == current:
                idx = i
                break
        self.category.setCurrentIndex(idx)
        self.category.blockSignals(False)
        cat = self.category.currentData() or "all"

        query = self.search.text().strip().lower()
        visible: list[dict[str, Any]] = []
        for group in groups:
            if cat != "all" and group["category"] != cat:
                continue
            if query:
                hay = " ".join(
                    [
                        group["name"],
                        group.get("summary") or "",
                        group["category"],
                        *[
                            " ".join(filter(None, [item.get("agent_name"), item.get("function_tags")]))
                            for item in group["items"]
                        ],
                    ]
                ).lower()
                if query not in hay:
                    continue
            visible.append(group)

        self.groups = visible
        self.table.setup_columns(self.agents)
        self.table.repopulate(visible)

        agent_label = ""
        if self.selected_agent_id is not None:
            agent = next((a for a in self.agents if a["id"] == self.selected_agent_id), None)
            agent_label = f"{agent['name']} · " if agent else ""
        active_now = sum(1 for g in visible if any(i.get("status") == "active" for i in g["items"]))
        self.meta.setText(
            f"{agent_label}共 {len(visible)} 个 skill · 已选择 0 个 · 亮起 Agent 图标 = 使用中，变暗 = 暂不使用"
        )

    def _refresh_batch_count(self) -> None:
        selected = self.table.selected_groups()
        self.meta.setText(
            self.meta.text().replace("已选择 0 个" if False else "", f"已选择 {len(selected)} 个")
        )
        self.batch_count.setText(f"已选择 {len(selected)} 项")

    def selected_groups(self) -> list[dict[str, Any]]:
        return self.table.selected_groups()

    # ---------- operations ---------------------------------------------------

    def add_agent(self) -> None:
        dialog = AddAgentDialog(self)
        if dialog.exec() != QDialog.DialogCode.Accepted:
            return
        name, path = dialog.values()

        def task():
            from app import services

            agent = services.create_agent(name, path)
            res = services.sync_agent(int(agent["id"]))
            return agent, res

        def ok(payload):
            agent, res = payload
            message = f"已添加并同步 {agent['name']}：扫描 {res.get('scanned', 0)} 个，活跃 {res.get('active', 0)} 个"
            self._push_notice(message)
            self.reload_all()

        self.run_bg(task, ok, "添加并同步…")

    def delete_selected_agent(self) -> None:
        items = self.agent_list.selectedItems()
        if not items:
            return
        agent_id = items[0].data(Qt.ItemDataRole.UserRole)
        if agent_id is None:
            QMessageBox.information(self, "提示", "请先选择具体 Agent（不是“全部”）")
            return
        agent = next((a for a in self.agents if a["id"] == agent_id), None)
        if not agent:
            return
        ok = QMessageBox.question(
            self,
            "确认",
            f"移除 Agent “{agent['name']}”的配置？不会删除源目录。",
        )
        if ok != QMessageBox.StandardButton.Yes:
            return

        def task():
            from app import services

            services.remove_agent(int(agent_id))

        self.run_bg(task, lambda _: (self.reload_all()), "移除中…")

    def edit_llm_config(self) -> None:
        dialog = LlmConfigDialog(self, self.llm_config or {})
        if dialog.exec() != QDialog.DialogCode.Accepted:
            return
        payload = dialog.payload()

        def task():
            from app import services

            return services.save_llm_config(payload)

        def ok(cfg):
            self.llm_config = cfg
            self._render_llm()
            self._push_notice(f"LLM 配置已保存到 .env：{cfg.get('model')}")

        self.run_bg(task, ok, "保存配置…")

    def sync_all(self) -> None:
        def task():
            from app import services

            return services.sync_all_agents()

        def ok(result):
            summary = services_summarize(self.skills)
            message = (
                f"同步完成：当前共 {summary['total']} 个 skill，使用中 {summary['active']} 个，"
                f"未使用 {summary['inactive']} 个，移除 {result.get('removed', 0)} 条失效记录"
            )
            self._push_notice(message)
            if result.get("errors"):
                self._push_notice("同步部分失败：" + "\n".join(result["errors"][:10]), level="error")
            self.reload_all()

        self.run_bg(task, ok, "同步全部…")

    def analyze_all(self, refresh: bool) -> None:
        if not (self.llm_config or {}).get("configured"):
            QMessageBox.information(self, "提示", "请先配置 LLM")
            return

        def task():
            from app import services

            return services.analyze_all_agents(refresh=refresh)

        def ok(result):
            message = f"AI 分析完成：请求 {result.get('requested', 0)} 个，成功 {result.get('analyzed', 0)} 个，失败 {result.get('failed', 0)} 个"
            self._push_notice(message)
            if result.get("errors"):
                self._push_notice("部分失败：" + "\n".join(result["errors"][:10]), level="error")
            self.reload_all()

        self.run_bg(task, ok, "AI 分析中，可能需要一些时间…")

    def analyze_selected(self) -> None:
        groups = self.selected_groups()
        if not groups:
            QMessageBox.information(self, "提示", "请先勾选或选中 skill")
            return
        if not (self.llm_config or {}).get("configured"):
            QMessageBox.information(self, "提示", "请先配置 LLM")
            return
        self._analyze_groups(groups)

    def _analyze_groups(self, groups: list[dict[str, Any]]) -> None:
        if not groups:
            return

        def task():
            from app import services

            for group in groups:
                for skill in group["items"]:
                    services.analyze_skill(int(skill["id"]))

        self.run_bg(task, lambda _: (self._push_notice(f"已 AI 分析 {len(groups)} 个 skill"), self.reload_all()), "AI 分析…")

    def set_selected_status(self, status: str) -> None:
        groups = self.selected_groups()
        if not groups:
            QMessageBox.information(self, "提示", "请先勾选或选中 skill")
            return

        def task():
            from app import services

            n = 0
            for group in groups:
                for skill in group["items"]:
                    services.set_skill_status(int(skill["id"]), status)
                    n += 1
            return n

        def ok(n):
            label = "点亮" if status == "active" else "熄灭"
            self._push_notice(f"已{label} {n} 个 skill")
            self.reload_all()

        self.run_bg(task, ok, "更新状态…")

    def delete_selected(self) -> None:
        groups = self.selected_groups()
        if not groups:
            QMessageBox.information(self, "提示", "请先勾选或选中 skill")
            return
        ok = QMessageBox.warning(
            self,
            "确认删除",
            f"彻底删除选中的 {len(groups)} 个 skill？\n\n此操作会删除所有对应 Agent 的源目录且不可恢复。",
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.No,
        )
        if ok != QMessageBox.StandardButton.Yes:
            return
        self._delete_groups(groups)

    def _delete_groups(self, groups: list[dict[str, Any]]) -> None:
        if not groups:
            return

        def task():
            from app import services

            n = 0
            for group in groups:
                for skill in group["items"]:
                    services.delete_skill_permanently(int(skill["id"]))
                    n += 1
            return n

        def ok(n):
            self._push_notice(f"已彻底删除 {n} 个 skill")
            self.reload_all()

        self.run_bg(task, ok, "删除中…")

    def _open_details(self, group: dict[str, Any]) -> None:
        dialog = SkillDetailDialog(self, group, self.agents)
        dialog.request_toggle.connect(self._on_toggle_from_detail)
        dialog.request_enable.connect(self._enable_for_agent)
        dialog.request_delete.connect(lambda sid: self._on_delete_from_detail(sid))
        dialog.exec()

    def _on_toggle_from_detail(self, skill_id: int, new_status: str) -> None:
        def task():
            from app import services

            return services.set_skill_status(int(skill_id), new_status)

        def ok(_):
            self._push_notice(f"已切换 skill 状态为 {new_status}")
            self.reload_all()

        self.run_bg(task, ok, "切换状态…")

    def _enable_for_agent(self, source_skill_id: int, target_agent_id: int) -> None:
        def task():
            from app import services

            return services.enable_skill_for_agent(int(source_skill_id), int(target_agent_id))

        def ok(row):
            self._push_notice(f"已复制并启用 skill 到 Agent")
            self.reload_all()

        self.run_bg(task, ok, "复制并启用…")

    def _on_delete_from_detail(self, skill_id: int) -> None:
        ok = QMessageBox.warning(
            self,
            "确认删除",
            "彻底删除该 skill？将删除源目录且不可恢复。",
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.No,
        )
        if ok != QMessageBox.StandardButton.Yes:
            return

        def task():
            from app import services

            services.delete_skill_permanently(int(skill_id))

        self.run_bg(task, lambda _: (self._push_notice("已删除 skill"), self.reload_all()), "删除中…")

    def _on_agent_icon_clicked(self, group: dict[str, Any], agent: dict[str, Any], item) -> None:
        if item is None:
            # missing → enable for this agent (copy)
            source = next((i for i in group["items"] if i.get("status") == "active"), group["items"][0] if group["items"] else None)
            if source is None:
                return
            self._enable_for_agent(int(source["id"]), int(agent["id"]))
        else:
            # toggle
            next_status = "inactive" if item.get("status") == "active" else "active"
            self._on_toggle_from_detail(int(item["id"]), next_status)


def services_summarize(skills):
    from app import services

    groups = services.group_skills(skills)
    active = sum(1 for g in groups if any(i.get("status") == "active" for i in g["items"]))
    return {"total": len(groups), "active": active, "inactive": len(groups) - active}


# ---------- entry -----------------------------------------------------------


def _setup_logging() -> Path:
    from app.runtime_paths import user_config_dir

    log_dir = user_config_dir()
    try:
        log_dir.mkdir(parents=True, exist_ok=True)
    except Exception:
        log_dir = Path.home() / ".skillmanage"
        log_dir.mkdir(parents=True, exist_ok=True)
    log_file = log_dir / "skillmanage.log"
    # basicConfig only works once; force reconfigure via handlers on root logger
    root = logging.getLogger()
    root.setLevel(logging.INFO)
    # clear existing handlers (in case basicConfig was called before)
    for h in list(root.handlers):
        try:
            h.close()
        except Exception:
            pass
        root.removeHandler(h)
    fmt = logging.Formatter("%(asctime)s [%(levelname)s] %(name)s: %(message)s")
    try:
        fh = logging.FileHandler(log_file, encoding="utf-8")
        fh.setFormatter(fmt)
        root.addHandler(fh)
    except Exception:
        pass
    # Console handler (may be None in GUI mode — safe-guarded)
    try:
        sh = logging.StreamHandler(sys.stderr)
        sh.setFormatter(fmt)
        root.addHandler(sh)
    except Exception:
        pass
    return log_file


def apply_theme(app: QApplication) -> None:
    app.setStyle("Fusion")
    palette = QPalette()
    palette.setColor(QPalette.ColorRole.Window, QColor("#f4f7fc"))
    palette.setColor(QPalette.ColorRole.WindowText, QColor("#111827"))
    palette.setColor(QPalette.ColorRole.Base, QColor("#ffffff"))
    palette.setColor(QPalette.ColorRole.AlternateBase, QColor("#eef3fb"))
    palette.setColor(QPalette.ColorRole.Text, QColor("#111827"))
    palette.setColor(QPalette.ColorRole.Button, QColor("#e8eefc"))
    palette.setColor(QPalette.ColorRole.ButtonText, QColor("#111827"))
    palette.setColor(QPalette.ColorRole.Highlight, QColor("#315cff"))
    palette.setColor(QPalette.ColorRole.HighlightedText, QColor("#ffffff"))
    palette.setColor(QPalette.ColorRole.ToolTipBase, QColor("#ffffff"))
    palette.setColor(QPalette.ColorRole.ToolTipText, QColor("#111827"))
    app.setPalette(palette)
    app.setStyleSheet(
        """
        QMainWindow { background: #eef5ff; }
        QFrame#sidebar {
            background: rgba(255,255,255,0.94);
            border: 1px solid rgba(148,163,184,0.35);
            border-radius: 14px;
        }
        QFrame#panel {
            background: rgba(255,255,255,0.85);
            border: 1px solid rgba(148,163,184,0.25);
            border-radius: 12px;
            padding: 4px;
        }
        QLabel#logo {
            background: qlineargradient(x1:0, y1:0, x2:1, y2:1, stop:0 #7c3aed, stop:1 #315cff);
            color: white; border-radius: 12px; padding: 6px 10px;
            font-weight: 700; font-size: 18px;
        }
        QLabel#brand { font-size: 18px; font-weight: 700; color: #1e293b; }
        QLabel#heading_title { font-size: 16px; font-weight: 700; color: #1e293b; }
        QLabel#muted { color: #64748b; font-size: 12px; }
        QListWidget {
            border: 1px solid rgba(148,163,184,0.3);
            border-radius: 10px; padding: 4px; background: #fff;
        }
        QListWidget::item { padding: 8px 10px; border-radius: 8px; }
        QListWidget::item:selected { background: #315cff; color: white; }
        QTableWidget {
            border: 1px solid rgba(148,163,184,0.3); border-radius: 10px;
            background: #fff; gridline-color: #e5e7eb;
        }
        QTableWidget::item:selected { background: #dbeafe; }
        QHeaderView::section {
            background: #f8fafc; padding: 8px; border: none;
            border-bottom: 1px solid #e5e7eb; font-weight: 600;
        }
        QPushButton {
            background: #e8eefc; border: 1px solid #c7d2fe;
            border-radius: 8px; padding: 7px 12px;
        }
        QPushButton:hover { background: #dbe4ff; }
        QPushButton:disabled { color: #94a3b8; }
        QPushButton#danger_text { color: #dc2626; }
        QLineEdit, QComboBox, QSpinBox {
            border: 1px solid #cbd5e1; border-radius: 8px; padding: 6px 8px; background: #fff;
        }
        QToolBar { background: transparent; spacing: 8px; border: none; }
        QStatusBar { background: transparent; }
        """
    )


def run_gui(argv: list[str] | None = None) -> int:
    # Write a marker file first to confirm exe started at all
    try:
        from app.runtime_paths import user_config_dir
        _d = user_config_dir()
        _d.mkdir(parents=True, exist_ok=True)
        (_d / "startup.mark").write_text("started\n", encoding="utf-8")
    except Exception:
        pass
    log_file = _setup_logging()
    try:
        from app.runtime_paths import apply_runtime_env

        apply_runtime_env()
        logging.getLogger("skillmanage").info("runtime env applied")

        args = argv if argv is not None else sys.argv
        app = QApplication(args)
        apply_theme(app)
        logging.getLogger("skillmanage").info("QApplication created")

        window = MainWindow()
        MainWindow._instance = window
        window.show()
        window.raise_()
        window.activateWindow()
        screen = QGuiApplication.primaryScreen()
        if screen is not None:
            geo = screen.availableGeometry()
            w = max(1100, min(1600, geo.width() - 80))
            h = max(700, min(1000, geo.height() - 80))
            window.resize(w, h)
            frame = window.frameGeometry()
            window.move(geo.center() - frame.center())
        logging.getLogger("skillmanage").info("main window shown, entering event loop")
        try:
            (_d2 := user_config_dir() / "startup.mark").write_text("running\n", encoding="utf-8")
        except Exception:
            pass
        ec = app.exec()
        logging.getLogger("skillmanage").info("event loop exited code=%s", ec)
        return ec
    except Exception as exc:  # noqa: BLE001
        log.exception("fatal error during startup: %s", exc)
        try:
            _app = QApplication.instance() or QApplication(sys.argv)
            QMessageBox.critical(
                None,
                "SkillManage 启动失败",
                f"启动时发生错误：{exc}\n\n详见日志：{log_file}\n\n{traceback.format_exc()[-1500:]}",
            )
        except Exception:
            pass
        return 1


if __name__ == "__main__":
    raise SystemExit(run_gui())
