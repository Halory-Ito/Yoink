import { Globe, Plug } from "lucide-react";

export function renderExtraPlatformIcon(id: string) {
  switch (id) {
    case "reddit":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <circle cx="12" cy="12" r="10" fill="#FF4500" />
          <circle cx="12" cy="13.5" r="5.2" fill="#FFFFFF" />
          <circle cx="10" cy="13" r="1" fill="#FF4500" />
          <circle cx="14" cy="13" r="1" fill="#FF4500" />
          <path
            d="M9.8 15.6c.7.6 1.5.8 2.2.8s1.5-.2 2.2-.8"
            fill="none"
            stroke="#FF4500"
            strokeWidth="1.2"
            strokeLinecap="round"
          />
          <circle cx="16.5" cy="7.2" r="1.2" fill="#FFFFFF" />
          <path d="M12 8.3 13.3 5.8 15.5 6.8" fill="none" stroke="#FFFFFF" strokeWidth="1.2" />
        </svg>
      );
    case "soundcloud":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#FF5500"
            d="M11.6 17h7.7a3.2 3.2 0 0 0 .5-6.4 4.8 4.8 0 0 0-8.6-2.4V17Zm-2 0V9.5a.8.8 0 0 0-1.6 0V17h1.6Zm-3 0v-5.6a.8.8 0 0 0-1.6 0V17h1.6Zm-3 0v-3.5a.8.8 0 0 0-1.6 0V17h1.6Z"
          />
        </svg>
      );
    case "bandcamp":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path fill="#1DA0C3" d="M2 17.5 8.4 6.5H22l-6.4 11H2Z" />
        </svg>
      );
    case "twitch":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#9146FF"
            d="M4.3 2 2 5.7v14.1h5.3V22l2.9-2.2h4.1l6.7-6.7V2H4.3Zm14.9 10.2-3 3h-4.7l-2.6 2.1v-2.1H5.6V3.8h13.6v8.4ZM15.5 6.7h-1.8v4.5h1.8V6.7Zm-4.5 0H9.2v4.5H11V6.7Z"
          />
        </svg>
      );
    case "niconico":
      return (
        <svg viewBox="0 0 24 24" className="size-5 text-text-bright" aria-hidden="true">
          <path
            fill="currentColor"
            d="M7.6 3.5 10.5 6h3l2.9-2.5 1.2 1.4L15.4 7H19a2.5 2.5 0 0 1 2.5 2.5v8A2.5 2.5 0 0 1 19 20h-1.5l1 1.8-1.5.7L15.6 20H8.4L7 22.5l-1.5-.7 1-1.8H5a2.5 2.5 0 0 1-2.5-2.5v-8A2.5 2.5 0 0 1 5 7h3.6L6.4 4.9l1.2-1.4ZM5 9v8.5h14V9H5Z"
          />
        </svg>
      );
    case "bluesky":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#1185FE"
            d="M5.7 4.4C8.4 6.4 11.2 10.6 12 12.6c.8-2 3.6-6.2 6.3-8.2 1.9-1.4 4.7-2.5 4.7 1 0 .7-.4 5.9-.6 6.8-.8 3-3.7 3.7-6.3 3.3 4.5.8 5.6 3.3 3.2 5.8-4.7 4.8-6.7-1.2-7.3-2.8-.1-.3-.1-.4-.1-.3 0-.1 0 0-.1.3-.6 1.6-2.6 7.6-7.3 2.8-2.4-2.5-1.3-5 3.2-5.8-2.6.4-5.5-.3-6.3-3.3C1.4 11.3 1 6.1 1 5.4c0-3.5 2.8-2.4 4.7-1Z"
          />
        </svg>
      );
    case "tumblr":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5" fill="#001935" />
          <path
            fill="#FFFFFF"
            d="M14.6 18.8c-2.6 0-4.6-1.4-4.6-4.6v-4H7.6V7.5c2.5-.6 3.6-2.8 3.8-4.3h2.6v4.1h3.1v2.9H14v3.9c0 1.2.6 1.7 1.7 1.7.5 0 1.1-.1 1.5-.3l.8 2.4c-.7.5-2 .9-3.4.9Z"
          />
        </svg>
      );
    case "artstation":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#13AFF0"
            d="M2 16.5 3.7 19.4a2 2 0 0 0 1.7 1h11.1l-2.2-3.9H2Zm19.7.1L14.2 3.8a2 2 0 0 0-1.7-1H9.1l10.2 17.6 2.4-4.1c.4-.6.4-1.2 0-1.7Zm-9.1-2.5L7.9 6l-4.7 8.1h9.4Z"
          />
        </svg>
      );
    case "deviantart":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <path
            fill="#05CC47"
            d="M17.5 2h-3.6l-.4.4-1.7 3.2-.5.4H6.5v4.9h2.9l.3.3-3.2 6.2V22h3.6l.4-.4 1.7-3.2.5-.4h4.8v-4.9h-2.9l-.3-.3 3.2-6.2V2Z"
          />
        </svg>
      );
    case "flickr":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <circle cx="7.5" cy="12" r="4.5" fill="#0063DC" />
          <circle cx="16.5" cy="12" r="4.5" fill="#FF0084" />
        </svg>
      );
    case "danbooru":
    case "yandere":
    case "gelbooru": {
      const bg = id === "danbooru" ? "#A4815E" : id === "yandere" ? "#EE8887" : "#006FFA";
      const letter = id === "danbooru" ? "D" : id === "yandere" ? "Y" : "G";
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5.5" fill={bg} />
          <text
            x="12"
            y="16.5"
            textAnchor="middle"
            fill="#FFFFFF"
            fontSize="13"
            fontWeight="800"
            fontFamily="sans-serif"
          >
            {letter}
          </text>
        </svg>
      );
    }
    case "xiaohongshu":
    case "plugin:xiaohongshu":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5.5" fill="#FF2442" />
          <text
            x="12"
            y="16"
            textAnchor="middle"
            fill="#FFFFFF"
            fontSize="10.5"
            fontWeight="800"
            fontFamily="sans-serif"
          >
            红
          </text>
        </svg>
      );
    case "weibo":
    case "plugin:weibo":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <circle cx="10.5" cy="14" r="6.8" fill="#E6162D" />
          <ellipse cx="10.2" cy="14.5" rx="4.2" ry="3.2" fill="#FFFFFF" />
          <circle cx="9.6" cy="14.6" r="1.5" fill="#1F1F1F" />
          <path
            d="M15.4 7.6a4.5 4.5 0 0 1 3.7 3.7M16.2 4.6a7.5 7.5 0 0 1 5.7 5.7"
            fill="none"
            stroke="#FF9900"
            strokeWidth="1.8"
            strokeLinecap="round"
          />
        </svg>
      );
    case "douyin":
    case "plugin:douyin":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5.5" fill="#161823" />
          <path
            fill="#25F4EE"
            d="M14.7 6h-2v8.2a2 2 0 1 1-2-2c.2 0 .4 0 .6.1v-2a4 4 0 1 0 3.4 4V10a5.2 5.2 0 0 0 3 .9V8.9a3.2 3.2 0 0 1-3-2.9Z"
            transform="translate(-0.5 -0.4)"
          />
          <path
            fill="#FE2C55"
            d="M14.7 6h-2v8.2a2 2 0 1 1-2-2c.2 0 .4 0 .6.1v-2a4 4 0 1 0 3.4 4V10a5.2 5.2 0 0 0 3 .9V8.9a3.2 3.2 0 0 1-3-2.9Z"
            transform="translate(0.5 0.4)"
          />
          <path
            fill="#FFFFFF"
            d="M14.7 6h-2v8.2a2 2 0 1 1-2-2c.2 0 .4 0 .6.1v-2a4 4 0 1 0 3.4 4V10a5.2 5.2 0 0 0 3 .9V8.9a3.2 3.2 0 0 1-3-2.9Z"
          />
        </svg>
      );
    case "threads":
    case "plugin:threads":
      return (
        <svg viewBox="0 0 24 24" className="size-5 text-text-bright" aria-hidden="true">
          <path
            fill="none"
            stroke="currentColor"
            strokeWidth="1.9"
            strokeLinecap="round"
            d="M15.8 11.4c-.3-2.5-1.8-3.9-4.1-3.9-2.2 0-3.8 1.5-3.9 3.6-.1 2.2 1.3 3.7 3.7 3.7 2 0 3.6-1 4.2-2.7.5-1.4.4-3.3-.4-4.7-1-1.8-3-2.9-5.3-2.9-3.6 0-6.2 2.9-6.2 7.2 0 4.5 2.7 7.6 6.8 7.6 2.8 0 4.9-1.2 6.1-3.1"
          />
        </svg>
      );
    case "github":
    case "plugin:github":
      return (
        <svg viewBox="0 0 24 24" className="size-5 text-text-bright" aria-hidden="true">
          <path
            fill="currentColor"
            d="M12 2a10 10 0 0 0-3.16 19.49c.5.09.68-.22.68-.48v-1.7c-2.78.6-3.37-1.34-3.37-1.34-.45-1.15-1.11-1.46-1.11-1.46-.91-.62.07-.61.07-.61 1 .07 1.53 1.03 1.53 1.03.9 1.52 2.34 1.08 2.91.83.09-.65.35-1.08.63-1.33-2.22-.25-4.56-1.11-4.56-4.95 0-1.09.39-1.99 1.03-2.69-.1-.25-.45-1.27.1-2.65 0 0 .84-.27 2.75 1.02a9.5 9.5 0 0 1 5 0c1.91-1.29 2.75-1.02 2.75-1.02.55 1.38.2 2.4.1 2.65.64.7 1.03 1.6 1.03 2.69 0 3.85-2.34 4.7-4.57 4.95.36.31.68.92.68 1.85v2.74c0 .27.18.58.69.48A10 10 0 0 0 12 2Z"
          />
        </svg>
      );
    case "spotify":
    case "plugin:spotify":
      return (
        <svg viewBox="0 0 24 24" className="size-5" aria-hidden="true">
          <circle cx="12" cy="12" r="10" fill="#1DB954" />
          <path
            d="M7.2 9.4c3.4-1 7.6-.8 10.6.9M7.9 12.6c2.8-.8 6.2-.6 8.8.8M8.6 15.6c2.2-.6 5-.4 7 .7"
            fill="none"
            stroke="#121212"
            strokeWidth="1.7"
            strokeLinecap="round"
          />
        </svg>
      );
    case "web-media":
    case "plugin:web-media":
      return <Globe className="size-5 text-announcement" />;
    default:
      return <Plug className="size-5 text-text-secondary" />;
  }
}
