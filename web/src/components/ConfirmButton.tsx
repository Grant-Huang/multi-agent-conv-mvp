// 两步确认按钮：第一次点击变为确认文字，3 秒内再点才执行。
// 用来替代 window.confirm()，确认提示留在界面里，不弹出阻塞式对话框。
import { useEffect, useState, type ReactNode } from "react";

export function ConfirmButton(props: {
  label: string;
  confirmLabel: string;
  onConfirm: () => void;
  disabled?: boolean;
  className?: string;
  /** 可选：测试钩子与前置图标（不影响原有调用方） */
  testId?: string;
  icon?: ReactNode;
}) {
  const { label, confirmLabel, onConfirm, disabled, className = "btn small", testId, icon } = props;
  const [armed, setArmed] = useState(false);

  // 3 秒后自动恢复，避免用户过了很久才点时误触发
  useEffect(() => {
    if (!armed) return;
    const t = setTimeout(() => setArmed(false), 3000);
    return () => clearTimeout(t);
  }, [armed]);

  return (
    <button
      type="button"
      className={`${className} ${armed ? "danger" : ""}`}
      disabled={disabled}
      data-testid={testId}
      onClick={() => {
        if (armed) {
          setArmed(false);
          onConfirm();
        } else {
          setArmed(true);
        }
      }}
    >
      {icon} {armed ? confirmLabel : label}
    </button>
  );
}
