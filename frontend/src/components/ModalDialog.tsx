import { useCallback, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react'

type Props = {
  open: boolean
  busy?: boolean
  labelledBy: string
  describedBy?: string
  className?: string
  initialFocusRef?: RefObject<HTMLElement | null>
  returnFocusRef?: RefObject<HTMLElement | null>
  onClose: () => void
  children: (requestClose: () => void) => ReactNode
}

const closeFallbackMs = 240

const focusableSelector = [
  '[data-autofocus]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  'a[href]',
  '[tabindex]:not([tabindex="-1"])'
].join(',')

export function ModalDialog({
  open,
  busy = false,
  labelledBy,
  describedBy,
  className = '',
  initialFocusRef,
  returnFocusRef,
  onClose,
  children
}: Props) {
  const dialogRef = useRef<HTMLDialogElement>(null)
  const capturedFocusRef = useRef<HTMLElement | null>(null)
  const pointerStartedOnBackdropRef = useRef(false)
  const closeRequestedRef = useRef(false)
  const [closing, setClosing] = useState(false)

  const finishClose = useCallback(() => {
    if (!closeRequestedRef.current) return
    closeRequestedRef.current = false
    onClose()
  }, [onClose])

  const requestClose = useCallback(() => {
    if (!open || busy || closeRequestedRef.current) return
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      onClose()
      return
    }
    closeRequestedRef.current = true
    setClosing(true)
  }, [busy, onClose, open])

  useEffect(() => {
    if (!closing) return
    const fallbackTimer = window.setTimeout(finishClose, closeFallbackMs)
    return () => window.clearTimeout(fallbackTimer)
  }, [closing, finishClose])

  useEffect(() => {
    const dialog = dialogRef.current
    if (!open || !dialog) {
      closeRequestedRef.current = false
      setClosing(false)
      return
    }

    capturedFocusRef.current = returnFocusRef?.current?.isConnected
      ? returnFocusRef.current
      : document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null
    const previousOverflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    if (!dialog.open) dialog.showModal()

    function focusFirstControl() {
      const focusTarget = initialFocusRef?.current
        ?? dialog?.querySelector<HTMLElement>('[data-autofocus]')
        ?? dialog?.querySelector<HTMLElement>(focusableSelector)
        ?? dialog?.querySelector<HTMLElement>('.modal-surface')
      focusTarget?.focus({ preventScroll: true })
    }

    let focusRecoveryTimer: number | undefined
    function recoverEscapedFocus() {
      if (!dialog?.open || dialog.contains(document.activeElement)) return
      focusFirstControl()
    }
    function scheduleFocusRecovery() {
      window.clearTimeout(focusRecoveryTimer)
      focusRecoveryTimer = window.setTimeout(recoverEscapedFocus, 0)
    }

    dialog.addEventListener('focusout', scheduleFocusRecovery)
    document.addEventListener('focusin', recoverEscapedFocus)
    focusFirstControl()

    return () => {
      window.clearTimeout(focusRecoveryTimer)
      dialog.removeEventListener('focusout', scheduleFocusRecovery)
      document.removeEventListener('focusin', recoverEscapedFocus)
      if (dialog.open) dialog.close()
      document.body.style.overflow = previousOverflow
      const restoreTarget = capturedFocusRef.current
      if (restoreTarget?.isConnected) {
        const restoreFocus = () => {
          if (restoreTarget.isConnected && !document.querySelector('dialog[open]')) {
            restoreTarget.focus({ preventScroll: true })
          }
        }
        restoreFocus()
        window.setTimeout(restoreFocus, 0)
      }
      capturedFocusRef.current = null
    }
  }, [initialFocusRef, open, returnFocusRef])

  return (
    <dialog
      ref={dialogRef}
      className="modal-dialog"
      aria-modal="true"
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      data-closing={closing ? 'true' : undefined}
      onCancel={(event) => {
        event.preventDefault()
        requestClose()
      }}
      onPointerDown={(event) => {
        pointerStartedOnBackdropRef.current = event.target === event.currentTarget
      }}
      onPointerUp={(event) => {
        const endedOnBackdrop = event.target === event.currentTarget
        if (pointerStartedOnBackdropRef.current && endedOnBackdrop) requestClose()
        pointerStartedOnBackdropRef.current = false
      }}
      onPointerCancel={() => {
        pointerStartedOnBackdropRef.current = false
      }}
    >
      <div
        className={`modal-surface ${className}`.trim()}
        tabIndex={-1}
        onTransitionEnd={(event) => {
          if (closing && event.target === event.currentTarget && event.propertyName === 'opacity') {
            finishClose()
          }
        }}
      >
        {children(requestClose)}
      </div>
    </dialog>
  )
}
