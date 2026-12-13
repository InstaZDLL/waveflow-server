// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "メンバーがこのライブラリに求めているものと、それを取得するワーカー。",
  "jobs.notYours":
    "このライブラリのリクエストを決められるのは、所有者と管理者だけです。",
  "jobs.kind.release": "アルバムなどのリリース",
  "jobs.policy.title": "レコードのリクエスト",
  "jobs.policy.detail":
    "このライブラリのメンバーが、ここにない音楽をリクエストできるかどうか、そして各リクエストがあなたの承認を待つかどうか。",
  "jobs.policy.off": "オフ：誰もリクエストできません",
  "jobs.policy.manual": "各リクエストは承認を待ちます",
  "jobs.policy.auto":
    "リクエストがエディションを指定していれば、すぐにキューへ",
  "jobs.policy.error": "選択を保存できませんでした。",
  "jobs.grants.title": "このライブラリのワーカー",
  "jobs.grants.detail":
    "ワーカーがここでできるのは、申告した機能のうちあなたが許可したものだけです。チェックを入れるまで何も許可されません。",
  "jobs.grants.error": "許可を保存できませんでした。",
  "jobs.grants.none":
    "このサーバーにはワーカーが登録されていません。登録は管理者が行います。",
  "jobs.grants.disabled": "管理者により無効化されています",
  "jobs.grants.of": "{name} がこのライブラリでできること",
  "jobs.grants.notInForce": "現在は無効",
  "jobs.grants.declaresNothing": "許可できる機能を何も申告していません。",
  "jobs.capability.acquireRelease": "アルバムなどのリリースを取得",
  "jobs.capability.acquireRecording": "個別の録音を取得",
  "jobs.capability.acquireClip": "ミュージックビデオを取得",
  "jobs.capability.catalogRead": "このライブラリのカタログを読む",
  "jobs.capability.audioRead": "このライブラリの音声を読む",
  "jobs.capability.deliver": "このライブラリにファイルを届ける",
  "jobs.capability.requestCreate": "自らリクエストを提案",
  "jobs.state.pending": "要判断",
  "jobs.state.queued": "待機中",
  "jobs.state.claimed": "取得中",
  "jobs.state.delivering": "配信中",
  "jobs.state.publishing": "公開処理中",
  "jobs.state.blocked": "停止中",
  "jobs.state.succeeded": "完了",
  "jobs.state.notFound": "見つかりません",
  "jobs.state.failed": "失敗",
  "jobs.state.refused": "却下",
  "jobs.state.cancelled": "キャンセル済み",
  "jobs.state.expired": "打ち切り",
  "jobs.state.merged": "統合済み",
  "jobs.phase.searching": "検索中",
  "jobs.phase.downloading": "ダウンロード中",
  "jobs.phase.converting": "変換中",
  "jobs.phase.delivering": "配信中",
  "jobs.blocked.finalPathTaken":
    "ファイルのひとつが使うはずの名前を、別のファイルがすでに使っています。",
  "jobs.blocked.fileMissing": "ファイルのひとつがなくなっています。",
  "jobs.blocked.unreadable": "ファイルのひとつを音楽として読み取れません。",
  "jobs.blocked.fileChanged":
    "ファイルのひとつが、届けられたものと違っています。",
  "jobs.blocked.diskError":
    "ディスクがファイルのひとつを受け付けませんでした。",
  "jobs.blocked.serverError": "サーバーがトラックの書き込みに失敗しました。",
  "jobs.error.unavailable": "ワーカーが見つけられませんでした。",
  "jobs.error.qualityUnavailable":
    "ワーカーが受け入れる音質では入手できません。",
  "jobs.error.rejectedContent":
    "ワーカーが見つけたものは、このレコードではありませんでした。",
  "jobs.error.timedOut": "ワーカーが時間切れになりました。",
  "jobs.error.internal": "ワーカーが失敗しました。",
  "jobs.error.publicationAbandoned": "公開処理は破棄されました。",
  "jobs.error.editionUnknown":
    "リクエストされたエディションは MusicBrainz にありません。",
  "jobs.error.editionNotInGroup":
    "リクエストされたエディションは別のレコードのものです。",
  "jobs.someone": "退会したメンバー",
  "jobs.untitled": "無題のリクエスト",
  "jobs.askedBy": "リクエスト：{names}",
  "jobs.nobodyLeft": "もう誰もリクエストしていません",
  "jobs.editionNamed": "リクエストがエディションを指定しています。",
  "jobs.heldBy": "担当：{name}",
  "jobs.attempt": "{count} 回目",
  "jobs.progress": "{title} の進行状況",
  "jobs.delivered": {
    one: "{count} 曲中 {delivered} 曲を配信",
    other: "{count} 曲中 {delivered} 曲を配信",
  },
  "jobs.missing": { one: "{count} 曲が不足", other: "{count} 曲が不足" },
  "jobs.approve": "承認",
  "jobs.refuse": "却下",
  "jobs.cancel": "中止",
  "jobs.retry": "再試行",
  "jobs.abandon": "破棄",
  "jobs.confirm": "もう一度クリックして確定",
  "jobs.toDecide": "要判断",
  "jobs.running": "進行中",
  "jobs.done": "終了",
  "jobs.none": "このライブラリへのリクエストはまだありません。",
  "jobs.incomplete":
    "一部のリクエストを読み込めませんでした。判断待ちのリクエストや停止中の公開処理が、下の一覧に表示されていない可能性があります。",
  "jobs.cut":
    "下の一覧には、以前のリクエストが表示されていない可能性があります。一覧の下にある「以前のリクエスト」から表示できます。",
  "jobs.older": "以前のリクエスト",
  "jobs.olderFailed": "以前のリクエストを読み込めませんでした。",
  "jobs.actionFailed": "実行できませんでした。",
  "jobs.catalogueDown":
    "現在 MusicBrainz に問い合わせできません。しばらくしてからもう一度お試しください。",
  "jobs.changed": "このリクエストはすでに状態が変わっていました。",
  "jobs.abandonRunning":
    "ファイルを取り消している最中です。完了すると一覧に反映されます。",
  "jobs.abandonAgain":
    "今回は最後まで破棄できませんでした。もう一度破棄してください。",
  "jobs.namedEditionRefused":
    "このリクエストが指定するエディションは取得できません。MusicBrainz に存在しないか、別のレコードのものです。このリクエストは却下するしかありません。",
  "jobs.edition.title": "{title} のエディション",
  "jobs.edition.close": "閉じる",
  "jobs.edition.detail":
    "レコードには複数のエディションがあり、それぞれ収録曲が異なります。ワーカーは選んだエディションだけを取得します。",
  "jobs.edition.none":
    "MusicBrainz には、このタイトルでこのレコードのエディションがありません。下に貼り付けてください。",
  "jobs.edition.paste":
    "一覧にない場合は、MusicBrainz のリリースの URL か ID を貼り付けてください",
  "jobs.edition.pasteUnread": "MusicBrainz のリリースではありません。",
  "jobs.edition.otherRecord":
    "このエディションは、リクエストされたものとは別のレコードのものです。",
  "jobs.edition.unknown": "そのリリースは MusicBrainz にありません。",
  "jobs.edition.refused":
    "このエディションは、登録されている内容のままでは取得できません。",
  "jobs.edition.conflict":
    "このエディションは承認できませんでした。その間にリクエストが変わったか、別のリクエストがすでにこのエディションを指定しています。",
  "jobs.edition.approve": "このエディションで承認",
};
