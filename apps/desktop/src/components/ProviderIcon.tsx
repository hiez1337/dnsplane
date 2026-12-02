import type React from "react";

interface ProviderIconProps {
  iconId: string;
  size?: number;
  className?: string;
}

export const KNOWN_ICON_IDS = [
  "cloudflare",
  "google",
  "quad9",
  "adguard",
  "controld",
  "mullvad",
  "nextdns",
  "yandex",
  "opendns",
  "cleanbrowsing",
  "libredns",
  "rethinkdns",
  "dnsforge",
  "dns-sb",
  "switch-ch",
  "quad101",
  "alidns",
  "uncensoreddns",
  "geohide",
  "magicdns",
  "malw",
  "comss",
  "dns-ai",
  "custom",
] as const;

/**
 * Built-in offline geometric SVG emblems for all resolver families.
 * Zero network requests; crisp at 16px-28px in both Dark and Light themes.
 */
export const ProviderIcon: React.FC<ProviderIconProps> = ({
  iconId,
  size = 20,
  className = "",
}) => {
  const key = iconId.toLowerCase();
  const baseProps = {
    width: size,
    height: size,
    viewBox: "0 0 24 24",
    fill: "none",
    xmlns: "http://www.w3.org/2000/svg",
    className,
    "aria-hidden": true as const,
  };

  switch (key) {
    case "cloudflare":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#F38020"
            fillOpacity="0.16"
            stroke="#F38020"
            strokeWidth="1.4"
          />
          <path
            d="M7.5 15.5h9a2.5 2.5 0 0 0 .4-4.97 4 4 0 0 0-7.65-1.18A2.75 2.75 0 0 0 7.5 15.5Z"
            stroke="#F38020"
            strokeWidth="1.6"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "google":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#4285F4"
            fillOpacity="0.15"
            stroke="#4285F4"
            strokeWidth="1.4"
          />
          <path
            d="M16.5 12.2h-4.4v2.1h2.5a2.8 2.8 0 1 1-.8-3.2l1.6-1.5A5 5 0 1 0 16.5 12.2Z"
            fill="#4285F4"
          />
        </svg>
      );
    case "quad9":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#3B82F6"
            fillOpacity="0.15"
            stroke="#3B82F6"
            strokeWidth="1.4"
          />
          <circle cx="11.5" cy="10.5" r="3" stroke="#60A5FA" strokeWidth="1.7" />
          <path
            d="M14.5 10.5v3.2a2.8 2.8 0 0 1-2.8 2.8H9.5"
            stroke="#60A5FA"
            strokeWidth="1.7"
            strokeLinecap="round"
          />
        </svg>
      );
    case "adguard":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#68BC71"
            fillOpacity="0.15"
            stroke="#68BC71"
            strokeWidth="1.4"
          />
          <path
            d="M12 6.2 17 8.4v3.4c0 3.1-2.1 5.1-5 6.2-2.9-1.1-5-3.1-5-6.2V8.4L12 6.2Z"
            stroke="#68BC71"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <path
            d="m9.6 12 1.6 1.7 3.3-3.5"
            stroke="#68BC71"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "controld":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#A855F7"
            fillOpacity="0.15"
            stroke="#A855F7"
            strokeWidth="1.4"
          />
          <circle cx="12" cy="12" r="4.5" stroke="#C084FC" strokeWidth="1.6" />
          <circle cx="12" cy="12" r="1.6" fill="#C084FC" />
        </svg>
      );
    case "mullvad":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#EAB308"
            fillOpacity="0.15"
            stroke="#EAB308"
            strokeWidth="1.4"
          />
          <path
            d="M7.5 15.5V8.8l4.5 3.6 4.5-3.6v6.7"
            stroke="#FACC15"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "nextdns":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#0EA5E9"
            fillOpacity="0.16"
            stroke="#0EA5E9"
            strokeWidth="1.4"
          />
          <path
            d="M8 15.5v-7l8 7v-7"
            stroke="#38BDF8"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "yandex":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#FC3F1D"
            fillOpacity="0.15"
            stroke="#FC3F1D"
            strokeWidth="1.4"
          />
          <path
            d="M13.8 16.5V7.5h-1.7a2.6 2.6 0 0 0-2.6 2.6c0 1.4 1 2.4 2.5 2.5h1.8m-2.1 0-2.7 3.9"
            stroke="#FC3F1D"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "opendns":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#06B6D4"
            fillOpacity="0.15"
            stroke="#06B6D4"
            strokeWidth="1.4"
          />
          <circle cx="12" cy="12" r="4.4" stroke="#22D3EE" strokeWidth="1.6" />
          <path
            d="M12 7.6v8.8M7.6 12h8.8"
            stroke="#22D3EE"
            strokeWidth="1.2"
            strokeOpacity="0.65"
          />
        </svg>
      );
    case "cleanbrowsing":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#10B981"
            fillOpacity="0.15"
            stroke="#10B981"
            strokeWidth="1.4"
          />
          <path
            d="M12 6.5 16.8 9v3c0 2.8-2 4.8-4.8 5.8-2.8-1-4.8-3-4.8-5.8V9L12 6.5Z"
            stroke="#34D399"
            strokeWidth="1.5"
          />
        </svg>
      );
    case "geohide":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#346BF1"
            fillOpacity="0.18"
            stroke="#346BF1"
            strokeWidth="1.4"
          />
          <path
            d="M12 6.4 17 10l-5 3.6L7 10l5-3.6Z"
            stroke="#60A5FA"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <path
            d="M7.5 13.8 12 17l4.5-3.2"
            stroke="#93C5FD"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "magicdns":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#8B5CF6"
            fillOpacity="0.18"
            stroke="#8B5CF6"
            strokeWidth="1.4"
          />
          <path
            d="m12 6.2 1.4 4.1 4.1 1.4-4.1 1.4-1.4 4.1-1.4-4.1-4.1-1.4 4.1-1.4L12 6.2Z"
            stroke="#A78BFA"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "malw":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#EC4899"
            fillOpacity="0.16"
            stroke="#EC4899"
            strokeWidth="1.4"
          />
          <path
            d="M7 15.5V8.5l5 4.2 5-4.2v7"
            stroke="#F472B6"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "comss":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#22C55E"
            fillOpacity="0.15"
            stroke="#22C55E"
            strokeWidth="1.4"
          />
          <path
            d="M15.4 9.5A4.4 4.4 0 1 0 15.4 14.5"
            stroke="#4ADE80"
            strokeWidth="1.8"
            strokeLinecap="round"
          />
          <circle cx="15.5" cy="12" r="1.2" fill="#4ADE80" />
        </svg>
      );
    case "dns-ai":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#6366F1"
            fillOpacity="0.18"
            stroke="#6366F1"
            strokeWidth="1.4"
          />
          <path
            d="M8 15.5 11.2 8h1.6L16 15.5M9.4 13h5.2"
            stroke="#818CF8"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "switch-ch":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#EF4444"
            fillOpacity="0.16"
            stroke="#EF4444"
            strokeWidth="1.4"
          />
          <path d="M12 7.5v9M7.5 12h9" stroke="#F87171" strokeWidth="2.1" strokeLinecap="round" />
        </svg>
      );
    case "quad101":
    case "alidns":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#F97316"
            fillOpacity="0.15"
            stroke="#F97316"
            strokeWidth="1.4"
          />
          <path
            d="M7.5 12h9M12 7.5l4.5 4.5-4.5 4.5"
            stroke="#FB923C"
            strokeWidth="1.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "libredns":
    case "rethinkdns":
    case "dnsforge":
    case "dns-sb":
    case "uncensoreddns":
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#71717A"
            fillOpacity="0.18"
            stroke="#71717A"
            strokeWidth="1.4"
          />
          <path
            d="M8.5 11.5V9.8a3.5 3.5 0 0 1 7 0v1.7"
            stroke="#D4D4D8"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <rect
            x="7.5"
            y="11.5"
            width="9"
            height="5.5"
            rx="1.5"
            stroke="#D4D4D8"
            strokeWidth="1.5"
          />
        </svg>
      );
    default:
      return (
        <svg {...baseProps}>
          <rect
            x="2"
            y="2"
            width="20"
            height="20"
            rx="5"
            fill="#346BF1"
            fillOpacity="0.16"
            stroke="#346BF1"
            strokeWidth="1.4"
          />
          <path d="M12 7v10M7 12h10" stroke="#60A5FA" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      );
  }
};
