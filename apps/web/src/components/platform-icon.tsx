import { Globe } from "lucide-react";
import { renderExtraPlatformIcon } from "./platform-icons-extra";

export function PlatformIcon({ id }: { id: string }) {
  switch (id) {
    case "youtube":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#FF0033"
            d="M23.5 6.2a3 3 0 0 0-2.1-2.1C19.5 3.5 12 3.5 12 3.5s-7.5 0-9.4.6A3 3 0 0 0 .5 6.2 31.4 31.4 0 0 0 0 12a31.4 31.4 0 0 0 .5 5.8 3 3 0 0 0 2.1 2.1c1.9.6 9.4.6 9.4.6s7.5 0 9.4-.6a3 3 0 0 0 2.1-2.1A31.4 31.4 0 0 0 24 12a31.4 31.4 0 0 0-.5-5.8Z"
          />
          <path fill="#FFFFFF" d="M9.6 15.6V8.4L15.9 12l-6.3 3.6Z" />
        </svg>
      );
    case "bilibili":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#FB7299"
            d="M7.6 3.3a1 1 0 0 1 1.4.2L10.8 6h2.4L15 3.5a1 1 0 1 1 1.6 1.2L15.6 6H19a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3V9a3 3 0 0 1 3-3h3.4L7.4 4.7a1 1 0 0 1 .2-1.4ZM5 8a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1H5Zm3.5 3a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0v-2a1 1 0 0 1 1-1Zm7 0a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0v-2a1 1 0 0 1 1-1Z"
          />
        </svg>
      );
    case "tiktok":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#25F4EE"
            d="M16.2 3h-2.7v11.3a2.6 2.6 0 1 1-2.6-2.6c.3 0 .5 0 .8.1V9a5.4 5.4 0 1 0 4.5 5.3V8.7a7.2 7.2 0 0 0 4.1 1.3V7.3A4.5 4.5 0 0 1 16.2 3Z"
            transform="translate(-0.6 -0.4)"
          />
          <path
            fill="#FE2C55"
            d="M16.2 3h-2.7v11.3a2.6 2.6 0 1 1-2.6-2.6c.3 0 .5 0 .8.1V9a5.4 5.4 0 1 0 4.5 5.3V8.7a7.2 7.2 0 0 0 4.1 1.3V7.3A4.5 4.5 0 0 1 16.2 3Z"
            transform="translate(0.6 0.4)"
          />
          <path
            fill="currentColor"
            d="M16.2 3h-2.7v11.3a2.6 2.6 0 1 1-2.6-2.6c.3 0 .5 0 .8.1V9a5.4 5.4 0 1 0 4.5 5.3V8.7a7.2 7.2 0 0 0 4.1 1.3V7.3A4.5 4.5 0 0 1 16.2 3Z"
          />
        </svg>
      );
    case "vimeo":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#1AB7EA"
            d="M22.8 7.1c-.1 2.2-1.6 5.2-4.6 9-3.1 4-5.7 6-7.8 6-1.3 0-2.4-1.2-3.3-3.6l-1.8-6.6c-.7-2.4-1.4-3.6-2.2-3.6-.2 0-.8.4-1.8 1.1L0 8c1.2-1 2.3-2.1 3.5-3.1 1.6-1.4 2.8-2.1 3.6-2.2 1.9-.2 3 1.1 3.5 3.9.5 3 .8 4.9 1 5.6.6 2.6 1.2 3.9 1.9 3.9.5 0 1.3-.8 2.4-2.5 1.1-1.7 1.6-2.9 1.7-3.8.2-1.4-.4-2.2-1.7-2.2-.6 0-1.2.1-1.9.4 1.2-4 3.6-6 7.1-5.8 2.6.1 3.8 1.8 3.7 4.9Z"
          />
        </svg>
      );
    case "pixiv":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#0096FA"
            d="M12.6 3.2c-4.7 0-8.6 3-9.7 7.1l1.7.7c.4-1.1 1.1-2.1 2-2.9v11.7a1 1 0 0 0 1 1h1.3a1 1 0 0 0 1-1v-3.2c.9.3 1.8.5 2.7.5 4.4 0 8-3.1 8-7s-3.6-6.9-8-6.9Zm-.2 11.4c-1 0-1.9-.3-2.5-.7V6.6c.7-.5 1.6-.8 2.6-.8 2.9 0 5.1 1.9 5.1 4.4s-2.3 4.4-5.2 4.4Z"
          />
        </svg>
      );
    case "x":
      return (
        <svg viewBox="0 0 24 24" className="size-4.5 text-text-bright" aria-hidden="true">
          <path
            fill="currentColor"
            d="M18.2 2.25h3.3l-7.2 8.26L22.8 21.75h-6.6l-5.2-6.77-5.9 6.77H1.8l7.7-8.84L1.3 2.25H8l4.7 6.18 5.5-6.18Zm-1.2 17.5h1.8L7.1 4.14H5.1L17 19.75Z"
          />
        </svg>
      );
    case "instagram":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <defs>
            <linearGradient id="ig-grad" x1="0%" y1="100%" x2="100%" y2="0%">
              <stop offset="0%" stopColor="#FD5949" />
              <stop offset="50%" stopColor="#D6249F" />
              <stop offset="100%" stopColor="#285AEB" />
            </linearGradient>
          </defs>
          <rect x="2" y="2" width="20" height="20" rx="6" fill="url(#ig-grad)" />
          <circle cx="12" cy="12" r="4.2" fill="none" stroke="#FFFFFF" strokeWidth="1.9" />
          <circle cx="17.3" cy="6.7" r="1.2" fill="#FFFFFF" />
        </svg>
      );
    case "pinterest":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#E60023"
            d="M12 2a10 10 0 0 0-3.6 19.3c-.1-.8-.1-2 0-2.9l1.2-5s-.3-.6-.3-1.5c0-1.4.8-2.4 1.8-2.4.9 0 1.3.6 1.3 1.4 0 .9-.6 2.1-.9 3.3-.2 1 .5 1.8 1.5 1.8 1.8 0 3.1-1.9 3.1-4.6 0-2.4-1.7-4.1-4.2-4.1-2.8 0-4.5 2.1-4.5 4.3 0 .9.3 1.8.8 2.3.1.1.1.2.1.3l-.3 1.1c0 .2-.1.2-.3.1-1.2-.6-2-2.3-2-3.8 0-3.1 2.3-5.9 6.5-5.9 3.4 0 6.1 2.4 6.1 5.7 0 3.4-2.1 6.1-5.1 6.1-1 0-1.9-.5-2.3-1.1l-.6 2.4c-.2.9-.8 2-1.2 2.7A10 10 0 1 0 12 2Z"
          />
        </svg>
      );
    case "kuaishou":
    case "plugin:kuaishou":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5.5" fill="#FF4906" />
          <circle cx="9.2" cy="8.2" r="2.2" fill="#FFFFFF" />
          <circle cx="14.6" cy="8.2" r="2.2" fill="#FFFFFF" />
          <rect x="6.6" y="11" width="8.6" height="6.4" rx="2" fill="#FFFFFF" />
          <path fill="#FFFFFF" d="M15.8 12.6 18.6 11v6.4l-2.8-1.6v-3.2Z" />
        </svg>
      );
    case "http":
      return <Globe className="size-5 text-brand" />;
    default:
      return renderExtraPlatformIcon(id);
  }
}
