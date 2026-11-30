// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "あなたの音楽を、あなたのやり方で",
  "login.heroTitle": "夜が来ると、ライブラリが目を覚ます。",
  "login.heroDetail":
    "プライベートなストリーミング、ひとつのカタログ、すべての画面で。",
  "login.server": "WaveFlow サーバー",
  "login.createAdmin": "管理者を作成",
  "login.welcome": "おかえりなさい",
  "login.setupDetail":
    "新しいサーバーです。最初の管理者アカウントを作成してください。",
  "login.setupToken": "セットアップトークン",
  "login.setupTokenHint":
    "サーバーはこのトークンをデータディレクトリ内の setup-token ファイルに書き出し、そのパスをログに記録しています。WAVEFLOW_SETUP_TOKEN を設定した場合は、その値を入力してください。",
  "login.setupTokenError":
    "セットアップトークンが正しくありません。setup-token ファイルからもう一度コピーしてください。",
  "login.username": "ユーザー名",
  "login.password": "パスワード",
  "login.setupError":
    "セットアップに失敗しました。有効なユーザー名と、12文字以上のパスワードを使用してください。",
  "login.error": "ユーザー名またはパスワードが正しくありません。",
  "login.originError":
    "このサーバーは {origin} からのサインインを受け付けません。WAVEFLOW_PUBLIC_URL に設定されたアドレスで開くか、その設定を修正してください。",
  "login.wait": "お待ちください…",
  "login.create": "作成してサインイン",
  "login.signIn": "サインイン",
  "login.offline": {
    one: "このブラウザに保存した{count}曲を聴く",
    other: "このブラウザに保存した{count}曲を聴く",
  },
  "login.setupTokenDocker":
    "Docker Compose では、サーバーが生成したトークンを次のコマンドで表示できます。WAVEFLOW_SETUP_TOKEN で設定した値はこのファイルにはありません:",
  "login.oidcButton": "{name} でサインイン",
  "login.oidcOr": "またはパスワードで",
  "login.oidcElsewhere":
    "{name} でのサインインは Home Assistant 内ではなく、サーバー自身のアドレスから行います。",
  "login.oidcStartError":
    "{name} に接続できませんでした。もう一度試すか、パスワードでサインインしてください。",
  "oidc.working": "サインインしています…",
  "oidc.failed":
    "サインインできませんでした。サインインページからやり直してください。",
  "oidc.cancelled": "ID プロバイダーでサインインが拒否されました。",
  "oidc.unavailable":
    "ID プロバイダーに接続できませんでした。後でもう一度試すか、パスワードでサインインしてください。",
  "oidc.notAllowed":
    "あなたの ID はこのサーバーで許可されたグループに属していません。管理者に問い合わせてください。",
  "oidc.accountUnavailable":
    "このサーバーにはあなたの ID に紐づくアカウントがなく、作成もできませんでした。管理者に問い合わせてください。",
  "login.oidcSetupButton": "{name} でセットアップ",
  "oidc.setupClosed":
    "このサーバーはその間にセットアップされ、何も作成されませんでした。代わりにサインインしてください。",
  "oidc.back": "サインインに戻る",
};
