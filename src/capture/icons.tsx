import type { ReactNode } from "react";

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="18"
      height="18"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const PenIcon = () => (
  <Icon>
    <path d="M4 20l1-4L17 4l3 3L8 19z" />
  </Icon>
);
export const LineIcon = () => (
  <Icon>
    <path d="M5 19L19 5" />
  </Icon>
);
export const ArrowIcon = () => (
  <Icon>
    <path d="M5 19L19 5M9 5h10v10" />
  </Icon>
);
export const RectIcon = () => (
  <Icon>
    <rect x="4" y="6" width="16" height="12" rx="1" />
  </Icon>
);
export const UndoIcon = () => (
  <Icon>
    <path d="M9 14L4 9l5-5M4 9h10a6 6 0 010 12h-3" />
  </Icon>
);
export const SaveIcon = () => (
  <Icon>
    <path d="M12 4v11M7 11l5 5 5-5M5 20h14" />
  </Icon>
);
export const CopyIcon = () => (
  <Icon>
    <path d="M5 12l5 5L19 7" />
  </Icon>
);
export const CloseIcon = () => (
  <Icon>
    <path d="M6 6l12 12M18 6L6 18" />
  </Icon>
);
