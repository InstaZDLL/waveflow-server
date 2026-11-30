// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "身份提供方",
  "identity.detail":
    "使用你在 {provider} 的账户登录此服务器。关联的是你在那里的身份，绝不是名字或电子邮件地址。",
  "identity.none": "尚未关联。关联后，除了密码，你还可以用 {provider} 登录。",
  "identity.link": "关联到 {provider}",
  "identity.linked": "关联于 {when}",
  "identity.lastSignIn": "最近一次经由它登录于 {when}",
  "identity.unlink": "解除关联",
  "identity.unlinkDetail": "输入密码以解除关联。解除后，你只能用密码登录。",
  "identity.unlinkAskAdmin":
    "此账户由身份提供方创建，没有可用于确认解除关联的密码。请联系管理员解除关联。",
  "identity.password": "你的密码",
  "identity.confirmUnlink": "解除与 {provider} 的关联",
  "identity.linkError": "无法连接 {provider}。请稍后再试。",
  "identity.linkElsewhere":
    "与 {provider} 关联需在服务器自己的地址上进行，而不是在 Home Assistant 中。",
  "identity.unlinkError": "无法解除关联。请重试。",
  "identity.signInAgain":
    "请先重新登录：这需要一个由你本人打开的会话，而不是由令牌授权的会话。",
  "identity.alreadyLinked": "此账户已关联。",
  "identity.wrongPassword":
    "这不是此账户的密码。由身份提供方创建的账户，在管理员为其设置密码之前没有密码。",
  "identity.linking": "正在关联你的账户…",
  "identity.linkConflict":
    "此身份已关联到此服务器上的某个账户，或你的账户已有关联。",
  "identity.backToSettings": "返回设置",
  "identity.invitationOpening": "正在打开邀请…",
  "identity.invitationLeft":
    "已从身份提供方的页面返回。要再次打开邀请，请重新打开其地址。",
  "identity.invitationInvalid":
    "此邀请已失效：它已被使用、被更新的邀请取代，或已过期。请向管理员索取新的邀请。",
  "identity.adminTitle": "身份提供方",
  "identity.adminLinked": "已关联为 {subject}",
  "identity.adminNone": "未关联",
  "identity.subject": "主体 (sub)",
  "identity.subjectHint":
    "此服务器为该用户收到的 sub，不一定是身份提供方页面上显示的标识符。如不确定，请发送邀请。",
  "identity.linkSubject": "关联",
  "identity.invite": "关联邀请",
  "identity.inviteOnce":
    "把这个地址发给账户的主人。它只显示一次，只能关联一个身份，并于 {when} 过期：",
  "identity.adminUnlink": "解除关联",
  "identity.adminUnlinkConfirm": "解除 {username} 的关联",
  "identity.adminUnlinkWarning": "解除关联后，此账户只能用密码登录。",
  "identity.createdByProvider":
    "此账户由身份提供方创建：可能没人知道它的密码，解除关联后它可能无法登录。请在解除后发送邀请，或先为它设置密码。",
  "identity.roleManaged": "它的角色跟随身份提供方的管理员组。",
  "identity.conflict": "该身份已属于另一个账户，或此账户已关联。",
  "identity.invalidSubject": "主体为 1 到 255 个字符，不能换行。",
  "identity.adminError": "操作未完成。请重试。",
};
