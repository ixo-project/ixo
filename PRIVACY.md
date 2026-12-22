# Ixo Browser — Privacy Policy

**Last updated:** December 22, 2026

Ixo Browser ("Ixo") is a local-first, open-source desktop web browser developed by `ixo-project`. Your data stays on your device.

## 1. Zero Telemetry & Zero Ixo Servers
- Ixo does **not** operate any backend servers, analytics, telemetry, crash-reporting collectors, or user accounts.
- Browsing history, bookmarks, downloads, sessions, site preferences, and reminders are stored strictly locally on your computer (`ixo.db` and local config files).
- Passwords, optional AI provider API keys, and optional Google Calendar OAuth tokens are encrypted at rest on your device using **AES-256-GCM** inside your local Ixo Vault.

## 2. Optional Third-Party Integrations (Strictly Opt-In)
All external integrations in Ixo are **disabled by default** and only activate when you explicitly configure or connect them:

- **Bring-Your-Own-Key (BYOK) AI Assistant:** Requests are sent directly from your computer to the AI provider endpoint you choose (e.g., Google Gemini API, OpenAI, Groq, OpenRouter, DeepSeek, or your local Ollama instance) only when you explicitly submit a prompt.
- **Google Calendar Auto-Sync:** If you choose to click **"Connect Google Calendar"** in Settings, Ixo requests the narrow `https://www.googleapis.com/auth/calendar.events` scope via OAuth 2.0 PKCE strictly to create calendar events on your primary calendar when you add a reminder in Ixo.
  - Ixo does **not** read, store, sell, or share your existing Google Calendar data with any third party.
  - Your OAuth access and refresh tokens are stored exclusively on your local machine in an AES-256-GCM encrypted file (`gcal_auth.enc`) and are deleted immediately when you click **Disconnect** in Settings.
  - Ixo's use of information received from Google APIs adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.
- **Optional `ntfy.sh` Phone Push:** Only if you enter a topic name in Settings, Ixo sends a single scheduled HTTP POST to `ntfy.sh` when you create a reminder.

## 3. Private / Incognito Windows
Private windows use an isolated temporary browser profile deleted on exit and never write to your local history, session, bookmarks, downloads, passwords, or reminders database.

## 4. Contact
For privacy questions or security reports, open an issue at [github.com/ixo-project/ixo](https://github.com/ixo-project/ixo).
