use iced::widget::{container, image, stack, text};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::ui::app::Message;
use crate::ui::icons;

pub struct FileIconSpec {
    pub svg: &'static str,
    pub tag: Option<&'static str>,
    pub color: Color,
}

// --- Archives ---
const SVG_ZIPPER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#d97706" d="M3 6a2 2 0 0 1 2-2h4.2l2 2H19a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/><path fill="#fef3c7" d="M11 6h2v2h-2zm-1 2h2v2h-2zm1 2h2v2h-2zm-1 2h2v2h-2z"/><rect x="10" y="14" width="4" height="3.5" rx="1" fill="#fffbeb"/></svg>"##;
const SVG_7Z: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#c2410c" d="M3 6a2 2 0 0 1 2-2h4.2l2 2H19a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/><path fill="#ffedd5" d="M11 6h2v2h-2zm-1 2h2v2h-2zm1 2h2v2h-2zm-1 2h2v2h-2z"/><rect x="10" y="14" width="4" height="3.5" rx="1" fill="#fff7ed"/></svg>"##;
const SVG_WINRAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="4" y="3" width="16" height="5" rx="1.2" fill="#9333ea"/><rect x="4" y="9.5" width="16" height="5" rx="1.2" fill="#2563eb"/><rect x="4" y="16" width="16" height="5" rx="1.2" fill="#16a34a"/><rect x="10" y="2.5" width="4" height="19" rx="0.8" fill="#f59e0b"/><rect x="10.8" y="10.2" width="2.4" height="3.6" rx="0.5" fill="#fef3c7"/></svg>"##;
const SVG_TAR_CRATE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2.2" fill="#b45309"/><path fill="#fde68a" d="M3 9h18v2.2H3z"/><rect x="10.2" y="4" width="3.6" height="16" fill="#f59e0b" opacity="0.85"/><rect x="9.5" y="12.5" width="5" height="3" rx="0.8" fill="#fef3c7"/></svg>"##;

// --- Installers & Packages ---
const SVG_DEB: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="#be123c"/><path fill="none" stroke="#ffe4e6" stroke-width="2" stroke-linecap="round" d="M13.5 18.2A6.5 6.5 0 1 1 17.5 10c0 2.6-2 4.3-4.2 4.3-1.8 0-3-1.2-3-2.7 0-1.2.9-2.1 2-2.1 1 0 1.6.7 1.6 1.5"/></svg>"##;
const SVG_RPM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#dc2626"/><path fill="none" stroke="#fee2e2" stroke-width="2" stroke-linecap="round" d="M7 15.5a6 6 0 1 1 10 0"/><path stroke="#ffffff" stroke-width="2" stroke-linecap="round" d="M12 13.5l3.5-3.8"/><circle cx="12" cy="13.8" r="1.4" fill="#ffffff"/></svg>"##;
const SVG_EXE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2.5" fill="#0284c7"/><path fill="#bae6fd" d="M3 8.5h18v1.5H3z"/><circle cx="6.2" cy="6.3" r="0.9" fill="#e0f2fe"/><circle cx="9.2" cy="6.3" r="0.9" fill="#e0f2fe"/><path fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M9 14l2 2 4-4"/></svg>"##;
const SVG_ISO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9.5" fill="#4f46e5"/><path fill="#a5b4fc" opacity="0.55" d="M12 2.5A9.5 9.5 0 0 1 21.5 12H12z"/><circle cx="12" cy="12" r="3.4" fill="#e0e7ff"/><circle cx="12" cy="12" r="1.4" fill="#312e81"/></svg>"##;
const SVG_DMG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="2.5" fill="#64748b"/><rect x="5" y="13.5" width="14" height="3.5" rx="1" fill="#cbd5e1"/><circle cx="16.5" cy="15.2" r="0.9" fill="#0f172a"/></svg>"##;
const SVG_APK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#22c55e" d="M5.5 14a6.5 6.5 0 0 1 13 0v3a1.5 1.5 0 0 1-1.5 1.5h-10A1.5 1.5 0 0 1 5.5 17z"/><path stroke="#22c55e" stroke-width="1.8" stroke-linecap="round" d="M8.5 8.5L6.8 5.8M15.5 8.5l1.7-2.7"/><circle cx="9.6" cy="12.5" r="1" fill="#ffffff"/><circle cx="14.4" cy="12.5" r="1" fill="#ffffff"/></svg>"##;
const SVG_APP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#4f46e5" d="M12 2.5L20.5 7v10L12 21.5 3.5 17V7z"/><path fill="none" stroke="#e0e7ff" stroke-width="1.7" stroke-linejoin="round" d="M3.5 7L12 11.8 20.5 7M12 11.8v9.7"/></svg>"##;

// --- Documents & Analytics ---
const SVG_PDF: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#dc2626" d="M6 2.5h8l4.5 4.5V20a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 20V4A1.5 1.5 0 0 1 6 2.5z"/><path fill="#fca5a5" d="M14 2.5V7h4.5z"/><path fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" d="M8 14.5c2-4.5 4-4.5 5.5 0M7.5 14c3-.8 6-.8 8.5 0"/></svg>"##;
const SVG_DOC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#2563eb" d="M6 2.5h8l4.5 4.5V20a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 20V4A1.5 1.5 0 0 1 6 2.5z"/><path fill="#93c5fd" d="M14 2.5V7h4.5z"/><path stroke="#ffffff" stroke-width="1.7" stroke-linecap="round" d="M8 10.5h8M8 14h8M8 17.5h5"/></svg>"##;
const SVG_XLS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#16a34a" d="M6 2.5h8l4.5 4.5V20a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 20V4A1.5 1.5 0 0 1 6 2.5z"/><path fill="#86efac" d="M14 2.5V7h4.5z"/><rect x="7.5" y="10" width="9" height="7.5" rx="0.8" fill="none" stroke="#ffffff" stroke-width="1.4"/><path stroke="#ffffff" stroke-width="1.3" d="M7.5 13.7h9M12 10v7.5"/></svg>"##;
const SVG_PPT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12.5" rx="2" fill="#ea580c"/><path stroke="#fdba74" stroke-width="1.8" stroke-linecap="round" d="M12 16.5V20M8.5 20h7"/><circle cx="11.5" cy="10.2" r="3.2" fill="#fff7ed"/><path fill="#ea580c" d="M11.5 10.2V7a3.2 3.2 0 0 1 3.2 3.2z"/></svg>"##;
const SVG_PBIX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3.5" fill="#1e293b"/><rect x="6" y="13" width="3.2" height="5.5" rx="0.8" fill="#eab308"/><rect x="10.4" y="9.5" width="3.2" height="9" rx="0.8" fill="#facc15"/><rect x="14.8" y="6" width="3.2" height="12.5" rx="0.8" fill="#fde047"/></svg>"##;
const SVG_TXT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#475569" d="M6 2.5h8l4.5 4.5V20a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 20V4A1.5 1.5 0 0 1 6 2.5z"/><path fill="#94a3b8" d="M14 2.5V7h4.5z"/><path stroke="#e2e8f0" stroke-width="1.6" stroke-linecap="round" d="M8 11h8M8 14.5h8M8 18h5"/></svg>"##;

// --- Media & yt-dlp ---
const SVG_IMAGE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2.5" fill="#10b981"/><circle cx="8.5" cy="9" r="1.8" fill="#ecfdf5"/><path fill="#d1fae5" d="M4.5 18l4.5-5 3.2 3.2 2.5-2.7L19.5 18z"/></svg>"##;
const SVG_VIDEO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4.5" width="18" height="15" rx="2.5" fill="#e11d48"/><path fill="#ffe4e6" d="M10 9.2l5.8 2.8-5.8 2.8z"/></svg>"##;
const SVG_AUDIO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#7c3aed"/><path fill="none" stroke="#f5f3ff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="M10 16V8.5l7-1.5v7.5"/><circle cx="8.2" cy="16.2" r="2" fill="#f5f3ff"/><circle cx="15.2" cy="14.7" r="2" fill="#f5f3ff"/></svg>"##;
const SVG_YOUTUBE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="2.5" y="5" width="19" height="14" rx="4" fill="#ef4444"/><polygon points="10,8.8 16.2,12 10,15.2" fill="#ffffff"/></svg>"##;
const SVG_TIKTOK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4.5" fill="#18181b"/><path fill="none" stroke="#22d3ee" stroke-width="2" stroke-linecap="round" d="M13 6.5v8.2a2.6 2.6 0 1 1-2.2-2.5M13 7.5a3.5 3.5 0 0 0 3.2 2.5"/><path fill="none" stroke="#ec4899" stroke-width="1.8" stroke-linecap="round" d="M13.8 7v8.2a2.6 2.6 0 1 1-2.2-2.5M13.8 8a3.5 3.5 0 0 0 3.2 2.5"/></svg>"##;
const SVG_INSTAGRAM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="5" fill="#e11d48"/><rect x="6.5" y="6.5" width="11" height="11" rx="3" fill="none" stroke="#ffffff" stroke-width="1.7"/><circle cx="12" cy="12" r="2.6" fill="none" stroke="#ffffff" stroke-width="1.7"/><circle cx="15.6" cy="8.4" r="0.9" fill="#ffffff"/></svg>"##;

// --- Code & Dev Languages ---
const SVG_RUST: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5" fill="#ea580c"/><circle cx="12" cy="12" r="5" fill="none" stroke="#fff7ed" stroke-width="2" stroke-dasharray="2.6 2"/><circle cx="12" cy="12" r="2" fill="#fff7ed"/></svg>"##;
const SVG_PYTHON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#3b82f6" d="M12 3.5c-3.5 0-3.3 1.5-3.3 1.5v1.8h3.4v.6H7.2S4.5 7 4.5 11s2.3 3.8 2.3 3.8h1.4v-2s-.1-2.3 2.2-2.3h3.6s2.1 0 2.1-2V5.6S16.4 3.5 12 3.5z"/><path fill="#facc15" d="M12 20.5c3.5 0 3.3-1.5 3.3-1.5v-1.8h-3.4v-.6h4.9s2.7.4 2.7-3.6-2.3-3.8-2.3-3.8h-1.4v2s.1 2.3-2.2 2.3H10s-2.1 0-2.1 2v2.9S7.6 20.5 12 20.5z"/></svg>"##;
const SVG_REACT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="2.5" y="2.5" width="19" height="19" rx="4" fill="#0f172a"/><ellipse cx="12" cy="12" rx="7.2" ry="2.8" fill="none" stroke="#38bdf8" stroke-width="1.4"/><ellipse cx="12" cy="12" rx="7.2" ry="2.8" transform="rotate(60 12 12)" fill="none" stroke="#38bdf8" stroke-width="1.4"/><ellipse cx="12" cy="12" rx="7.2" ry="2.8" transform="rotate(120 12 12)" fill="none" stroke="#38bdf8" stroke-width="1.4"/><circle cx="12" cy="12" r="1.5" fill="#38bdf8"/></svg>"##;
const SVG_JS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3" fill="#eab308"/><path fill="none" stroke="#18181b" stroke-width="2" stroke-linecap="round" d="M10.5 10v5a1.8 1.8 0 0 1-3.2 1.1M17 11.2c-.6-.8-2.4-1-2.7.2-.3 1.2 2.8 1.3 2.7 3-.1 1.5-2.1 1.8-3.1.8"/></svg>"##;
const SVG_TS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3" fill="#2563eb"/><path fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" d="M7 10.5h4.5M9.2 10.5V16M17 11.2c-.6-.8-2.4-1-2.7.2-.3 1.2 2.8 1.3 2.7 3-.1 1.5-2.1 1.8-3.1.8"/></svg>"##;
const SVG_HTML: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#ea580c" d="M4 3h16l-1.5 15.5L12 21l-6.5-2.5z"/><path fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="M9 9.5L6.8 12 9 14.5M15 9.5l2.2 2.5-2.2 2.5"/></svg>"##;
const SVG_CSS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#2563eb" d="M4 3h16l-1.5 15.5L12 21l-6.5-2.5z"/><path fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" d="M8.5 8.5h7l-.8 3.5h-5.4l4.8 3.5-2.1.8-2.4-.8"/></svg>"##;
const SVG_BLADE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#ef4444"/><path fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linejoin="round" d="M7 8l5-2.5L17 8v6l-5 2.5L7 14zM12 10.5V16.5M7 8l5 2.5 5-2.5"/></svg>"##;
const SVG_PHP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><ellipse cx="12" cy="12" rx="9.5" ry="6.5" fill="#4f46e5"/><path fill="none" stroke="#e0e7ff" stroke-width="1.8" stroke-linecap="round" d="M7 14v-4h2a1.4 1.4 0 0 1 0 2.8H7M11.8 14v-4m0 2h2.4m0-2v4M16.5 14v-4h1.6"/></svg>"##;
const SVG_JAVA: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#dc2626"/><path fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" d="M7.5 11.5h7.5v3.5a3 3 0 0 1-3 3h-1.5a3 3 0 0 1-3-3zM15 12.2h1.6a1.4 1.4 0 0 1 0 2.8H15M10 8.5c0-1 .8-1.3.8-2.2M12.8 8.5c0-1 .8-1.3.8-2.2"/></svg>"##;
const SVG_DART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#0284c7" d="M5 12l7-7h5.5L19 10.5 12 19H7z"/><path fill="#38bdf8" d="M7 7l10 10H9.5L5 12.5z"/></svg>"##;
const SVG_VUE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="3,5 7.2,5 12,13.5 16.8,5 21,5 12,20.5" fill="#10b981"/><polygon points="7.2,5 10.2,5 12,8.4 13.8,5 16.8,5 12,13.5" fill="#334155"/></svg>"##;
const SVG_SVELTE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#f97316"/><path fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" d="M14.8 8.2c-1.5-1.2-4.6-.8-5 1-.4 1.8 4.8 2 4.4 4.2-.4 2-3.6 2.4-5.2 1.1"/></svg>"##;
const SVG_ASTRO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#7c3aed"/><polygon points="12,5.5 16.5,16.5 13.5,15 12,17.5 10.5,15 7.5,16.5" fill="#ffffff"/></svg>"##;
const SVG_GRAPHQL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="12,3 20,7.5 20,16.5 12,21 4,16.5 4,7.5" fill="none" stroke="#ec4899" stroke-width="1.9"/><polygon points="12,5 18.2,16 5.8,16" fill="none" stroke="#ec4899" stroke-width="1.5"/></svg>"##;
const SVG_RUBY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="7,4 17,4 21,9.5 12,20 3,9.5" fill="#e11d48"/><path fill="none" stroke="#ffe4e6" stroke-width="1.4" d="M3 9.5h18M7 4l5 16 5-16"/></svg>"##;
const SVG_ELIXIR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#7c3aed" d="M12 3c4.2 5.2 6.5 8.8 6.5 12a6.5 6.5 0 1 1-13 0C5.5 11.8 7.8 8.2 12 3z"/></svg>"##;
const SVG_SWIFT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4.5" fill="#f97316"/><path fill="#ffffff" d="M16.8 14.5c.8-2.5-.5-5.5-2.6-7.3 1 2.2.8 4.4-.5 5.6-2-1.2-3.9-3-5.2-4.8.8 2 2.2 3.8 3.9 5.1-1.7-.4-3.4-1.3-4.9-2.5 1.3 2.5 4.2 4.6 7.4 4.5 1.2 0 2.3.5 3.1 1.3.2-1-.3-1.5-1.2-1.9z"/></svg>"##;
const SVG_ZIG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="3.5" fill="#d97706"/><polygon points="13.5,5.5 7,13 11.5,13 10.5,18.5 17,11 12.5,11" fill="#ffffff"/></svg>"##;
const SVG_LUA: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><circle cx="11.5" cy="12.5" r="7.8" fill="#2563eb"/><circle cx="14.5" cy="9.5" r="2.1" fill="#ffffff"/><circle cx="19" cy="5.5" r="1.8" fill="#60a5fa"/></svg>"##;
const SVG_NIX: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="none" stroke="#38bdf8" stroke-width="2" stroke-linecap="round" d="M12 3v18M4.2 7.5l15.6 9M19.8 7.5l-15.6 9"/><circle cx="12" cy="12" r="2.6" fill="#0284c7"/></svg>"##;
const SVG_PRISMA: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="12,3 19.5,17.5 11.5,20.5 4.5,16.5" fill="#0d9488"/><path stroke="#ccfbf1" stroke-width="1.6" d="M12 3l-.5 17.5"/></svg>"##;
const SVG_NOTEBOOK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#ea580c"/><ellipse cx="12" cy="12" rx="6.5" ry="2.6" fill="none" stroke="#fff7ed" stroke-width="1.8"/><circle cx="7.5" cy="7.5" r="1.3" fill="#fed7aa"/><circle cx="16.5" cy="16.5" r="1.3" fill="#fed7aa"/></svg>"##;
const SVG_SQL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><ellipse cx="12" cy="6.5" rx="7" ry="2.8" fill="#0284c7"/><path fill="#0369a1" d="M5 6.5v11c0 1.6 3.1 2.8 7 2.8s7-1.2 7-2.8v-11c0 1.6-3.1 2.8-7 2.8S5 8.1 5 6.5z"/><path fill="none" stroke="#bae6fd" stroke-width="1.4" d="M5 12c0 1.5 3.1 2.6 7 2.6s7-1.1 7-2.6"/></svg>"##;
const SVG_TERMINAL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2.8" fill="#1e293b"/><path fill="none" stroke="#4ade80" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M7 9.5l3.5 2.5L7 14.5M12.5 15h4.5"/></svg>"##;
const SVG_BRACES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#ca8a04"/><path fill="none" stroke="#fefce8" stroke-width="2" stroke-linecap="round" d="M9.5 7.5C8 7.5 8 9 8 10.5S6.8 12 6.8 12 8 12 8 13.5 8 16.5 9.5 16.5M14.5 7.5c1.5 0 1.5 1.5 1.5 3s1.2 1.5 1.2 1.5-1.2 0-1.2 1.5 0 3-1.5 3"/></svg>"##;
const SVG_HEX_BLUE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="12,2.5 20.5,7.2 20.5,16.8 12,21.5 3.5,16.8 3.5,7.2" fill="#2563eb"/><path fill="none" stroke="#dbeafe" stroke-width="1.9" stroke-linecap="round" d="M9.2 9.5L6.8 12l2.4 2.5M14.8 9.5l2.4 2.5-2.4 2.5"/></svg>"##;
const SVG_HEX_CYAN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="12,2.5 20.5,7.2 20.5,16.8 12,21.5 3.5,16.8 3.5,7.2" fill="#0891b2"/><path fill="none" stroke="#cffafe" stroke-width="1.9" stroke-linecap="round" d="M9.2 9.5L6.8 12l2.4 2.5M14.8 9.5l2.4 2.5-2.4 2.5"/></svg>"##;
const SVG_HEX_PURPLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><polygon points="12,2.5 20.5,7.2 20.5,16.8 12,21.5 3.5,16.8 3.5,7.2" fill="#7c3aed"/><path fill="none" stroke="#ede9fe" stroke-width="1.9" stroke-linecap="round" d="M9.2 9.5L6.8 12l2.4 2.5M14.8 9.5l2.4 2.5-2.4 2.5"/></svg>"##;
const SVG_CODE_GENERIC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><rect x="3" y="3" width="18" height="18" rx="4" fill="#334155"/><path fill="none" stroke="#94a3b8" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="M8.5 9L5.8 12l2.7 3M15.5 9l2.7 3-2.7 3M13 8l-2 8"/></svg>"##;
const SVG_GENERIC: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="28" height="28" viewBox="0 0 24 24"><path fill="#475569" d="M6 2.5h8l4.5 4.5V20a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 20V4A1.5 1.5 0 0 1 6 2.5z"/><path fill="#94a3b8" d="M14 2.5V7h4.5z"/></svg>"##;

pub fn file_icon_spec(filename: &str, url: &str) -> FileIconSpec {
    let lower = filename.trim().to_ascii_lowercase();

    // Multi-part extensions first
    if lower.ends_with(".blade.php") {
        return FileIconSpec {
            svg: SVG_BLADE,
            tag: Some("BLADE"),
            color: Color::from_rgb8(0xef, 0x44, 0x44),
        };
    }
    if lower.ends_with(".tar.gz")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tar.zst")
        || lower.ends_with(".tar.lz4")
        || lower.ends_with(".tgz")
    {
        return FileIconSpec {
            svg: SVG_TAR_CRATE,
            tag: Some("TAR"),
            color: Color::from_rgb8(0xb4, 0x53, 0x09),
        };
    }

    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");

    // yt-dlp video/audio downloads get distinct platform emblems
    if let Some(site) = crate::browser::video_download::detect_video_site(url) {
        if matches!(ext, "mp3" | "m4a" | "opus" | "flac" | "wav" | "ogg" | "aac") {
            return FileIconSpec {
                svg: SVG_AUDIO,
                tag: Some("MP3"),
                color: Color::from_rgb8(0x8b, 0x5c, 0xf6),
            };
        }
        return match site {
            "YouTube" => FileIconSpec {
                svg: SVG_YOUTUBE,
                tag: None,
                color: Color::from_rgb8(0xef, 0x44, 0x44),
            },
            "TikTok" => FileIconSpec {
                svg: SVG_TIKTOK,
                tag: None,
                color: Color::from_rgb8(0xec, 0x48, 0x99),
            },
            "Instagram" => FileIconSpec {
                svg: SVG_INSTAGRAM,
                tag: None,
                color: Color::from_rgb8(0xe1, 0x1d, 0x48),
            },
            _ => FileIconSpec {
                svg: SVG_VIDEO,
                tag: Some("VID"),
                color: Color::from_rgb8(0xe1, 0x1d, 0x48),
            },
        };
    }

    match ext {
        // Documents & Analytics
        "pdf" => FileIconSpec { svg: SVG_PDF, tag: Some("PDF"), color: Color::from_rgb8(0xdc, 0x26, 0x26) },
        "doc" => FileIconSpec { svg: SVG_DOC, tag: Some("DOC"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "docx" => FileIconSpec { svg: SVG_DOC, tag: Some("DOCX"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "odt" | "rtf" => FileIconSpec { svg: SVG_DOC, tag: Some("DOC"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "xls" => FileIconSpec { svg: SVG_XLS, tag: Some("XLS"), color: Color::from_rgb8(0x16, 0xa3, 0x4a) },
        "xlsx" => FileIconSpec { svg: SVG_XLS, tag: Some("XLSX"), color: Color::from_rgb8(0x16, 0xa3, 0x4a) },
        "csv" => FileIconSpec { svg: SVG_XLS, tag: Some("CSV"), color: Color::from_rgb8(0x16, 0xa3, 0x4a) },
        "ods" => FileIconSpec { svg: SVG_XLS, tag: Some("ODS"), color: Color::from_rgb8(0x16, 0xa3, 0x4a) },
        "ppt" => FileIconSpec { svg: SVG_PPT, tag: Some("PPT"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "pptx" => FileIconSpec { svg: SVG_PPT, tag: Some("PPTX"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "odp" => FileIconSpec { svg: SVG_PPT, tag: Some("ODP"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "pbix" => FileIconSpec { svg: SVG_PBIX, tag: Some("PBIX"), color: Color::from_rgb8(0xea, 0xb3, 0x08) },
        "txt" | "log" => FileIconSpec { svg: SVG_TXT, tag: Some("TXT"), color: Color::from_rgb8(0x64, 0x74, 0x8b) },
        "md" => FileIconSpec { svg: SVG_TXT, tag: Some("MD"), color: Color::from_rgb8(0x64, 0x74, 0x8b) },

        // Media
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" | "avif" | "heic" => {
            FileIconSpec { svg: SVG_IMAGE, tag: None, color: Color::from_rgb8(0x10, 0xb9, 0x81) }
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "m4v" => {
            FileIconSpec { svg: SVG_VIDEO, tag: None, color: Color::from_rgb8(0xe1, 0x1d, 0x48) }
        }
        "mp3" | "wav" | "flac" | "ogg" | "opus" | "m4a" | "aac" => {
            FileIconSpec { svg: SVG_AUDIO, tag: None, color: Color::from_rgb8(0x8b, 0x5c, 0xf6) }
        }

        // Archives
        "zip" => FileIconSpec { svg: SVG_ZIPPER, tag: Some("ZIP"), color: Color::from_rgb8(0xd9, 0x77, 0x06) },
        "7z" => FileIconSpec { svg: SVG_7Z, tag: Some("7Z"), color: Color::from_rgb8(0xc2, 0x41, 0x0c) },
        "rar" => FileIconSpec { svg: SVG_WINRAR, tag: Some("RAR"), color: Color::from_rgb8(0x93, 0x33, 0xea) },
        "tar" | "gz" | "xz" | "bz2" | "zst" => {
            FileIconSpec { svg: SVG_TAR_CRATE, tag: Some("TAR"), color: Color::from_rgb8(0xb4, 0x53, 0x09) }
        }

        // Packages & Installers
        "exe" => FileIconSpec { svg: SVG_EXE, tag: Some("EXE"), color: Color::from_rgb8(0x02, 0x84, 0xc7) },
        "msi" => FileIconSpec { svg: SVG_EXE, tag: Some("MSI"), color: Color::from_rgb8(0x02, 0x84, 0xc7) },
        "deb" => FileIconSpec { svg: SVG_DEB, tag: Some("DEB"), color: Color::from_rgb8(0xbe, 0x12, 0x3c) },
        "rpm" => FileIconSpec { svg: SVG_RPM, tag: Some("RPM"), color: Color::from_rgb8(0xdc, 0x26, 0x26) },
        "iso" | "img" => FileIconSpec { svg: SVG_ISO, tag: Some("ISO"), color: Color::from_rgb8(0x4f, 0x46, 0xe5) },
        "dmg" => FileIconSpec { svg: SVG_DMG, tag: Some("DMG"), color: Color::from_rgb8(0x64, 0x74, 0x8b) },
        "apk" | "aab" => FileIconSpec { svg: SVG_APK, tag: Some("APK"), color: Color::from_rgb8(0x22, 0xc5, 0x5e) },
        "appimage" | "flatpak" | "snap" | "pkg" => {
            FileIconSpec { svg: SVG_APP, tag: Some("APP"), color: Color::from_rgb8(0x4f, 0x46, 0xe5) }
        }

        // Programming Languages & Config
        "rs" => FileIconSpec { svg: SVG_RUST, tag: Some("RS"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "py" | "pyw" => FileIconSpec { svg: SVG_PYTHON, tag: Some("PY"), color: Color::from_rgb8(0x3b, 0x82, 0xf6) },
        "js" | "mjs" | "cjs" => FileIconSpec { svg: SVG_JS, tag: Some("JS"), color: Color::from_rgb8(0xea, 0xb3, 0x08) },
        "ts" | "mts" | "cts" => FileIconSpec { svg: SVG_TS, tag: Some("TS"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "tsx" => FileIconSpec { svg: SVG_REACT, tag: Some("TSX"), color: Color::from_rgb8(0x38, 0xbd, 0xf8) },
        "jsx" => FileIconSpec { svg: SVG_REACT, tag: Some("JSX"), color: Color::from_rgb8(0x38, 0xbd, 0xf8) },
        "html" | "htm" => FileIconSpec { svg: SVG_HTML, tag: Some("HTML"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "css" | "scss" | "sass" | "less" => {
            FileIconSpec { svg: SVG_CSS, tag: Some("CSS"), color: Color::from_rgb8(0x25, 0x63, 0xeb) }
        }
        "php" => FileIconSpec { svg: SVG_PHP, tag: Some("PHP"), color: Color::from_rgb8(0x4f, 0x46, 0xe5) },
        "go" => FileIconSpec { svg: SVG_HEX_CYAN, tag: Some("GO"), color: Color::from_rgb8(0x08, 0x91, 0xb2) },
        "c" => FileIconSpec { svg: SVG_HEX_BLUE, tag: Some("C"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "cpp" | "cc" | "cxx" | "hpp" | "h" => {
            FileIconSpec { svg: SVG_HEX_BLUE, tag: Some("C++"), color: Color::from_rgb8(0x25, 0x63, 0xeb) }
        }
        "cs" => FileIconSpec { svg: SVG_HEX_PURPLE, tag: Some("C#"), color: Color::from_rgb8(0x7c, 0x3a, 0xed) },
        "java" => FileIconSpec { svg: SVG_JAVA, tag: Some("JAVA"), color: Color::from_rgb8(0xdc, 0x26, 0x26) },
        "kt" | "kts" => FileIconSpec { svg: SVG_HEX_PURPLE, tag: Some("KT"), color: Color::from_rgb8(0x7c, 0x3a, 0xed) },
        "dart" => FileIconSpec { svg: SVG_DART, tag: Some("DART"), color: Color::from_rgb8(0x02, 0x84, 0xc7) },
        "vue" => FileIconSpec { svg: SVG_VUE, tag: Some("VUE"), color: Color::from_rgb8(0x10, 0xb9, 0x81) },
        "svelte" => FileIconSpec { svg: SVG_SVELTE, tag: Some("SVLT"), color: Color::from_rgb8(0xf9, 0x73, 0x16) },
        "astro" => FileIconSpec { svg: SVG_ASTRO, tag: Some("ASTR"), color: Color::from_rgb8(0x7c, 0x3a, 0xed) },
        "graphql" | "gql" => FileIconSpec { svg: SVG_GRAPHQL, tag: Some("GQL"), color: Color::from_rgb8(0xec, 0x48, 0x99) },
        "rb" => FileIconSpec { svg: SVG_RUBY, tag: Some("RB"), color: Color::from_rgb8(0xe1, 0x1d, 0x48) },
        "ex" | "exs" => FileIconSpec { svg: SVG_ELIXIR, tag: Some("EX"), color: Color::from_rgb8(0x7c, 0x3a, 0xed) },
        "scala" => FileIconSpec { svg: SVG_HEX_PURPLE, tag: Some("SCLA"), color: Color::from_rgb8(0xdc, 0x26, 0x26) },
        "swift" => FileIconSpec { svg: SVG_SWIFT, tag: Some("SWFT"), color: Color::from_rgb8(0xf9, 0x73, 0x16) },
        "m" | "mm" => FileIconSpec { svg: SVG_HEX_BLUE, tag: Some("OBJC"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "zig" => FileIconSpec { svg: SVG_ZIG, tag: Some("ZIG"), color: Color::from_rgb8(0xd9, 0x77, 0x06) },
        "lua" => FileIconSpec { svg: SVG_LUA, tag: Some("LUA"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "r" => FileIconSpec { svg: SVG_HEX_BLUE, tag: Some("R"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "pl" | "pm" => FileIconSpec { svg: SVG_HEX_CYAN, tag: Some("PL"), color: Color::from_rgb8(0x08, 0x91, 0xb2) },
        "ps1" => FileIconSpec { svg: SVG_TERMINAL, tag: Some("PS1"), color: Color::from_rgb8(0x25, 0x63, 0xeb) },
        "sh" | "bash" | "zsh" | "fish" => {
            FileIconSpec { svg: SVG_TERMINAL, tag: Some("SH"), color: Color::from_rgb8(0x22, 0xc5, 0x5e) }
        }
        "nix" => FileIconSpec { svg: SVG_NIX, tag: Some("NIX"), color: Color::from_rgb8(0x38, 0xbd, 0xf8) },
        "hs" => FileIconSpec { svg: SVG_HEX_PURPLE, tag: Some("HS"), color: Color::from_rgb8(0x7c, 0x3a, 0xed) },
        "sol" => FileIconSpec { svg: SVG_HEX_CYAN, tag: Some("SOL"), color: Color::from_rgb8(0x64, 0x74, 0x8b) },
        "prisma" => FileIconSpec { svg: SVG_PRISMA, tag: Some("PRSM"), color: Color::from_rgb8(0x0d, 0x94, 0x88) },
        "ipynb" => FileIconSpec { svg: SVG_NOTEBOOK, tag: Some("IPYB"), color: Color::from_rgb8(0xea, 0x58, 0x0c) },
        "sql" | "db" | "sqlite" => {
            FileIconSpec { svg: SVG_SQL, tag: Some("SQL"), color: Color::from_rgb8(0x02, 0x84, 0xc7) }
        }
        "json" => FileIconSpec { svg: SVG_BRACES, tag: Some("JSON"), color: Color::from_rgb8(0xca, 0x8a, 0x04) },
        "toml" => FileIconSpec { svg: SVG_BRACES, tag: Some("TOML"), color: Color::from_rgb8(0xca, 0x8a, 0x04) },
        "yaml" | "yml" => FileIconSpec { svg: SVG_BRACES, tag: Some("YAML"), color: Color::from_rgb8(0xca, 0x8a, 0x04) },
        "xml" | "ini" | "conf" => {
            FileIconSpec { svg: SVG_CODE_GENERIC, tag: Some("CFG"), color: Color::from_rgb8(0x64, 0x74, 0x8b) }
        }
        _ => FileIconSpec { svg: SVG_GENERIC, tag: None, color: Color::from_rgb8(0x47, 0x55, 0x69) },
    }
}

pub fn view_download_file_icon<'a>(filename: &str, url: &str) -> Element<'a, Message> {
    let spec = file_icon_spec(filename, url);
    let handle = icons::icon_handle(spec.svg, 28);
    let base = container(image(handle).width(Length::Fixed(26.0)).height(Length::Fixed(26.0)))
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(32.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Start);

    if let Some(tag) = spec.tag {
        let color = spec.color;
        let fs = if tag.len() >= 5 { 6.5 } else if tag.len() == 4 { 7.0 } else { 7.5 };
        let pill = container(
            text(tag)
                .size(fs)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..iced::Font::DEFAULT
                })
                .color(Color::WHITE),
        )
        .padding([1, 3])
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba(
                color.r * 0.85,
                color.g * 0.85,
                color.b * 0.85,
                0.95,
            ))),
            border: Border {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                width: 0.8,
                radius: 3.5.into(),
            },
            ..container::Style::default()
        });

        let tag_layer = container(pill)
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(32.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::End);

        container(stack![base, tag_layer])
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(32.0))
            .into()
    } else {
        container(
            image(icons::icon_handle(spec.svg, 28))
                .width(Length::Fixed(28.0))
                .height(Length::Fixed(28.0)),
        )
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(32.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_file_type_svgs_parse_and_render_non_blank() {
        let opts = resvg::usvg::Options::default();
        let all_svgs = [
            SVG_ZIPPER, SVG_7Z, SVG_WINRAR, SVG_TAR_CRATE, SVG_DEB, SVG_RPM, SVG_EXE, SVG_ISO,
            SVG_DMG, SVG_APK, SVG_APP, SVG_PDF, SVG_DOC, SVG_XLS, SVG_PPT, SVG_PBIX, SVG_TXT,
            SVG_IMAGE, SVG_VIDEO, SVG_AUDIO, SVG_YOUTUBE, SVG_TIKTOK, SVG_INSTAGRAM, SVG_RUST,
            SVG_PYTHON, SVG_REACT, SVG_JS, SVG_TS, SVG_HTML, SVG_CSS, SVG_BLADE, SVG_PHP,
            SVG_JAVA, SVG_DART, SVG_VUE, SVG_SVELTE, SVG_ASTRO, SVG_GRAPHQL, SVG_RUBY, SVG_ELIXIR,
            SVG_SWIFT, SVG_ZIG, SVG_LUA, SVG_NIX, SVG_PRISMA, SVG_NOTEBOOK, SVG_SQL, SVG_TERMINAL,
            SVG_BRACES, SVG_HEX_BLUE, SVG_HEX_CYAN, SVG_HEX_PURPLE, SVG_CODE_GENERIC, SVG_GENERIC,
        ];
        for svg in all_svgs {
            let tree = resvg::usvg::Tree::from_str(svg, &opts).expect("SVG must parse");
            let mut pixmap = resvg::tiny_skia::Pixmap::new(28, 28).unwrap();
            let sz = tree.size();
            let scale = (28.0 / sz.width()).min(28.0 / sz.height());
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            assert!(pixmap.data().chunks_exact(4).any(|px| px[3] > 0));
        }
    }

    #[test]
    fn maps_archives_packages_pbix_ytdlp_and_code_languages() {
        assert_eq!(file_icon_spec("archive.zip", "").tag, Some("ZIP"));
        assert_eq!(file_icon_spec("archive.7z", "").tag, Some("7Z"));
        assert_eq!(file_icon_spec("books.rar", "").tag, Some("RAR"));
        assert_eq!(file_icon_spec("ixo.tar.gz", "").tag, Some("TAR"));
        assert_eq!(file_icon_spec("ixo.deb", "").tag, Some("DEB"));
        assert_eq!(file_icon_spec("ixo.rpm", "").tag, Some("RPM"));
        assert_eq!(file_icon_spec("dashboard.pbix", "").tag, Some("PBIX"));
        assert_eq!(file_icon_spec("index.blade.php", "").tag, Some("BLADE"));
        assert_eq!(file_icon_spec("api.php", "").tag, Some("PHP"));
        assert_eq!(file_icon_spec("main.rs", "").tag, Some("RS"));
        assert_eq!(file_icon_spec("App.tsx", "").tag, Some("TSX"));
        assert_eq!(file_icon_spec("flake.nix", "").tag, Some("NIX"));
        assert_eq!(file_icon_spec("train.ipynb", "").tag, Some("IPYB"));
        assert_eq!(
            file_icon_spec("vid.mp4", "https://www.youtube.com/watch?v=abc").svg,
            SVG_YOUTUBE
        );
    }
}
