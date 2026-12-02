import type React from "react";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  ariaLabel?: string;
  size?: "default" | "sm";
  disabled?: boolean;
  className?: string;
}

/**
 * Accessible toggle switch (`role="switch"`) styled to match DNSPlane's monochrome UI.
 */
export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  ariaLabel,
  size = "default",
  disabled = false,
  className = "",
}) => {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      data-checked={checked ? "true" : "false"}
      data-size={size}
      onClick={(e) => {
        e.stopPropagation();
        if (!disabled) onChange(!checked);
      }}
      className={`dp-switch ${className}`.trim()}
    >
      <span className="dp-switch-thumb" aria-hidden="true" />
    </button>
  );
};
