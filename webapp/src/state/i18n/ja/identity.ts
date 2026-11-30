// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "ID プロバイダー",
  "identity.detail":
    "{provider} のアカウントでこのサーバーにサインインします。連携するのは向こうでのあなたの ID で、名前やメールアドレスではありません。",
  "identity.none":
    "未連携です。連携すると、パスワードに加えて {provider} でもサインインできます。",
  "identity.link": "{provider} と連携",
  "identity.linked": "{when} に連携",
  "identity.lastSignIn": "最終サインイン {when}",
  "identity.unlink": "連携を解除",
  "identity.unlinkDetail":
    "連携を解除するにはパスワードを入力してください。解除後はパスワードでのみサインインします。",
  "identity.unlinkAskAdmin":
    "このアカウントはプロバイダーが作成したため、リンク解除を確認するパスワードがありません。管理者に解除を依頼してください。",
  "identity.password": "パスワード",
  "identity.confirmUnlink": "{provider} との連携を解除",
  "identity.linkError":
    "{provider} に接続できませんでした。あとでもう一度お試しください。",
  "identity.linkElsewhere":
    "{provider} とのリンクは Home Assistant 内ではなく、サーバー自身のアドレスから行います。",
  "identity.unlinkError":
    "連携を解除できませんでした。もう一度お試しください。",
  "identity.signInAgain":
    "先にサインインし直してください。トークンが許可したセッションではなく、ご自身で開いたセッションが必要です。",
  "identity.alreadyLinked": "このアカウントはすでに連携済みです。",
  "identity.wrongPassword":
    "このアカウントのパスワードではありません。プロバイダーが作成したアカウントには、管理者が設定するまでパスワードがありません。",
  "identity.linking": "アカウントを連携しています…",
  "identity.linkConflict":
    "この ID はすでにこのサーバーのアカウントと連携しているか、あなたのアカウントがすでに連携済みです。",
  "identity.backToSettings": "設定に戻る",
  "identity.invitationOpening": "招待を開いています…",
  "identity.invitationLeft":
    "プロバイダーのページから戻りました。招待をもう一度開くには、そのアドレスを再度開いてください。",
  "identity.invitationInvalid":
    "この招待はもう使えません。使用済みか、新しい招待に置き換えられたか、期限切れです。管理者に新しい招待を依頼してください。",
  "identity.adminTitle": "ID プロバイダー",
  "identity.adminLinked": "{subject} として連携",
  "identity.adminNone": "未連携",
  "identity.subject": "サブジェクト (sub)",
  "identity.subjectHint":
    "このサーバーがその人について受け取る sub です。プロバイダーの画面に表示される識別子と同じとは限りません。迷ったら招待を送ってください。",
  "identity.linkSubject": "連携",
  "identity.invite": "連携の招待",
  "identity.inviteOnce":
    "このアドレスをアカウントの持ち主に送ってください。表示は一度きりで、連携できる ID は一つ、{when} に失効します:",
  "identity.adminUnlink": "連携を解除",
  "identity.adminUnlinkConfirm": "{username} の連携を解除",
  "identity.adminUnlinkWarning":
    "解除すると、このアカウントはパスワードでのみサインインします。",
  "identity.createdByProvider":
    "このアカウントはプロバイダーが作成しました。パスワードは誰も知らない可能性があり、解除するとサインインする手段がなくなるおそれがあります。解除後に招待を送るか、先にパスワードを設定してください。",
  "identity.roleManaged": "ロールはプロバイダーの管理者グループに従います。",
  "identity.conflict":
    "その ID はすでに別のアカウントのものか、このアカウントがすでに連携済みです。",
  "identity.invalidSubject":
    "サブジェクトは 1〜255 文字で、改行を含められません。",
  "identity.adminError": "完了できませんでした。もう一度お試しください。",
};
