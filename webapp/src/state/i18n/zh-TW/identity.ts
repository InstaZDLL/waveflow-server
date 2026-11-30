// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "身分提供者",
  "identity.detail":
    "使用你在 {provider} 的帳號登入此伺服器。連結的是你在那裡的身分，絕不是名稱或電子郵件地址。",
  "identity.none": "尚未連結。連結後，除了密碼，你也能用 {provider} 登入。",
  "identity.link": "連結到 {provider}",
  "identity.linked": "連結於 {when}",
  "identity.lastSignIn": "最近一次經由它登入於 {when}",
  "identity.unlink": "解除連結",
  "identity.unlinkDetail": "輸入密碼以解除連結。解除後，你只能用密碼登入。",
  "identity.unlinkAskAdmin":
    "此帳號由身分提供者建立，沒有可用來確認解除連結的密碼。請聯絡管理員解除連結。",
  "identity.password": "你的密碼",
  "identity.confirmUnlink": "解除與 {provider} 的連結",
  "identity.linkError": "無法連線到 {provider}。請稍後再試。",
  "identity.linkElsewhere":
    "與 {provider} 連結需在伺服器本身的位址進行，而不是在 Home Assistant 中。",
  "identity.unlinkError": "無法解除連結。請再試一次。",
  "identity.signInAgain":
    "請先重新登入：這需要由你本人開啟的工作階段，而不是由權杖授權的工作階段。",
  "identity.alreadyLinked": "此帳號已連結。",
  "identity.wrongPassword":
    "這不是此帳號的密碼。由身分提供者建立的帳號，在管理員為其設定密碼之前沒有密碼。",
  "identity.linking": "正在連結你的帳號…",
  "identity.linkConflict":
    "此身分已連結到此伺服器上的某個帳號，或你的帳號已有連結。",
  "identity.backToSettings": "返回設定",
  "identity.invitationOpening": "正在開啟邀請…",
  "identity.invitationLeft":
    "已從身分提供者的頁面返回。若要再次開啟邀請，請重新開啟其位址。",
  "identity.invitationInvalid":
    "此邀請已失效：它已被使用、被較新的邀請取代，或已過期。請向管理員索取新的邀請。",
  "identity.adminTitle": "身分提供者",
  "identity.adminLinked": "已連結為 {subject}",
  "identity.adminNone": "未連結",
  "identity.subject": "主體 (sub)",
  "identity.subjectHint":
    "此伺服器為該使用者收到的 sub，不一定是身分提供者頁面上顯示的識別碼。若不確定，請傳送邀請。",
  "identity.linkSubject": "連結",
  "identity.invite": "連結邀請",
  "identity.inviteOnce":
    "把這個網址傳給帳號的主人。它只顯示一次，只能連結一個身分，並於 {when} 到期：",
  "identity.adminUnlink": "解除連結",
  "identity.adminUnlinkConfirm": "解除 {username} 的連結",
  "identity.adminUnlinkWarning": "解除連結後，此帳號只能用密碼登入。",
  "identity.createdByProvider":
    "此帳號由身分提供者建立：可能沒有人知道它的密碼，解除連結後它可能無法登入。請在解除後傳送邀請，或先為它設定密碼。",
  "identity.roleManaged": "它的角色跟隨身分提供者的管理員群組。",
  "identity.conflict": "該身分已屬於另一個帳號，或此帳號已連結。",
  "identity.invalidSubject": "主體為 1 到 255 個字元，不能換行。",
  "identity.adminError": "操作未完成。請再試一次。",
};
