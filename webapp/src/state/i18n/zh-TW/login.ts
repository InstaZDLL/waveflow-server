// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "你的音樂，由你作主",
  "login.heroTitle": "夜幕降臨，音樂庫甦醒。",
  "login.heroDetail": "私人串流，一個音樂庫，所有裝置都能聽。",
  "login.server": "WaveFlow 伺服器",
  "login.createAdmin": "建立管理員",
  "login.welcome": "歡迎回來",
  "login.setupDetail": "這是一台新的伺服器。請建立第一個管理員帳號。",
  "login.setupToken": "初始設定權杖",
  "login.setupTokenHint":
    "伺服器已將它寫入資料目錄中的 setup-token 檔案，記錄檔中會列出該檔案的路徑。如果你設定了 WAVEFLOW_SETUP_TOKEN，請輸入那個值。",
  "login.setupTokenError":
    "初始設定權杖不正確。請從 setup-token 檔案重新複製。",
  "login.username": "使用者名稱",
  "login.password": "密碼",
  "login.setupError":
    "初始設定失敗。請使用有效的使用者名稱，密碼至少 12 個字元。",
  "login.error": "使用者名稱或密碼錯誤。",
  "login.originError":
    "此伺服器不接受來自 {origin} 的登入。請透過 WAVEFLOW_PUBLIC_URL 中設定的位址開啟，或更正該設定。",
  "login.wait": "請稍候…",
  "login.create": "建立並登入",
  "login.signIn": "登入",
  "login.offline": {
    one: "收聽這個瀏覽器中離線保存的 {count} 首歌曲",
    other: "收聽這個瀏覽器中離線保存的 {count} 首歌曲",
  },
  "login.setupTokenDocker":
    "使用 Docker Compose 時，可用以下指令查看伺服器產生的權杖；在 WAVEFLOW_SETUP_TOKEN 中設定的值不在該檔案中：",
  "login.oidcButton": "使用 {name} 登入",
  "login.oidcOr": "或使用密碼",
  "login.oidcElsewhere":
    "使用 {name} 登入需在伺服器本身的位址進行，而不是在 Home Assistant 中。",
  "login.oidcStartError": "無法連線至 {name}。請重試，或使用密碼登入。",
  "oidc.working": "正在登入…",
  "oidc.failed": "登入未完成。請從登入頁面重新開始。",
  "oidc.cancelled": "身分提供者拒絕了此次登入。",
  "oidc.unavailable": "無法連線至身分提供者。請稍後重試，或使用密碼登入。",
  "oidc.notAllowed": "你的身分不屬於此伺服器允許的任何群組。請聯絡管理員。",
  "oidc.accountUnavailable":
    "此伺服器上沒有與你的身分連結的帳戶，也無法建立。請聯絡管理員。",
  "login.oidcSetupButton": "使用 {name} 進行設定",
  "oidc.setupClosed":
    "此伺服器在此期間已完成設定，未建立任何內容。請直接登入。",
  "oidc.back": "返回登入",
};
