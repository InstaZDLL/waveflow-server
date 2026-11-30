// Sign-in and first-run setup.
import type { TranslationValue } from "..";
import type { login as en } from "../en/login";

export const login: Record<keyof typeof en, TranslationValue> = {
  "login.heroEyebrow": "你的音乐，你做主",
  "login.heroTitle": "夜幕降临，音乐库苏醒。",
  "login.heroDetail": "私享流媒体，一个音乐库，畅听于所有设备。",
  "login.server": "WaveFlow 服务器",
  "login.createAdmin": "创建管理员",
  "login.welcome": "欢迎回来",
  "login.setupDetail": "这是一台新服务器。请创建第一个管理员账户。",
  "login.setupToken": "初始化令牌",
  "login.setupTokenHint":
    "服务器已将它写入数据目录中的 setup-token 文件，日志中会给出该文件的路径。如果你设置了 WAVEFLOW_SETUP_TOKEN，请输入那个值。",
  "login.setupTokenError":
    "初始化令牌不正确。请从 setup-token 文件中重新复制。",
  "login.username": "用户名",
  "login.password": "密码",
  "login.setupError": "初始化失败。请使用有效的用户名，密码至少 12 个字符。",
  "login.error": "用户名或密码错误。",
  "login.originError":
    "此服务器不接受来自 {origin} 的登录。请通过 WAVEFLOW_PUBLIC_URL 中设置的地址打开它，或更正该设置。",
  "login.wait": "请稍候…",
  "login.create": "创建并登录",
  "login.signIn": "登录",
  "login.offline": {
    one: "收听此浏览器中离线保存的 {count} 首曲目",
    other: "收听此浏览器中离线保存的 {count} 首曲目",
  },
  "login.setupTokenDocker":
    "使用 Docker Compose 时，可用以下命令查看服务器生成的令牌；在 WAVEFLOW_SETUP_TOKEN 中设置的值不在该文件中：",
  "login.oidcButton": "使用 {name} 登录",
  "login.oidcOr": "或使用密码",
  "login.oidcElsewhere":
    "使用 {name} 登录需在服务器自己的地址上进行，而不是在 Home Assistant 中。",
  "login.oidcStartError": "无法连接 {name}。请重试，或使用密码登录。",
  "oidc.working": "正在登录…",
  "oidc.failed": "登录未完成。请从登录页面重新开始。",
  "oidc.cancelled": "身份提供商拒绝了此次登录。",
  "oidc.unavailable": "无法连接身份提供商。请稍后重试，或使用密码登录。",
  "oidc.notAllowed": "你的身份不属于此服务器允许的任何群组。请联系管理员。",
  "oidc.accountUnavailable":
    "此服务器上没有与你的身份关联的账户，也无法创建。请联系管理员。",
  "login.oidcSetupButton": "使用 {name} 进行设置",
  "oidc.setupClosed":
    "此服务器在此期间已完成设置，未创建任何内容。请直接登录。",
  "oidc.back": "返回登录",
};
