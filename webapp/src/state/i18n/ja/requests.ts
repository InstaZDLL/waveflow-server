// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "リクエスト",
  "requests.detail":
    "このサーバーにリクエストしたアルバムと、それぞれの状況です。",
  "requests.section": "ライブラリにありませんか？",
  "requests.sectionDetail":
    "タイトル（絞り込むにはアーティストも）で MusicBrainz を検索し、ライブラリにないアルバムをリクエストできます。",
  "requests.look": "MusicBrainz で探す",
  "requests.recordTitle": "アルバムのタイトル",
  "requests.recordArtist": "アーティスト（任意）",
  "requests.setAside": {
    one: "{count} 件はライブラリにすでにあるものと思われるため、表示していません。",
    other:
      "{count} 件はライブラリにすでにあるものと思われるため、表示していません。",
  },
  "requests.showAll": "それでも表示する",
  "requests.libraryUnread":
    "ライブラリにすでにあるものを確認できなかったため、何も除外していません。もう一度探すと確認します。",
  "requests.looking": "MusicBrainz に問い合わせ中…",
  "requests.lookFailed":
    "現在 MusicBrainz に問い合わせできません。しばらくしてからもう一度お試しください。",
  "requests.nothingElse":
    "この検索について、ライブラリにないものは MusicBrainz にありません。",
  "requests.offline":
    "現在オンラインのワーカーがありません。リクエストはワーカーが戻るまで待機します。",
  "requests.ask": "リクエスト",
  "requests.dialogTitle": "{title} をリクエスト",
  "requests.note": "判断する人へのメモ",
  "requests.noteHint": "任意。希望するエディションなど。",
  "requests.send": "リクエストを送信",
  "requests.mine": "自分のリクエストを見る",
  "requests.error.off": "このライブラリはリクエストを受け付けなくなりました。",
  "requests.error.already": "このアルバムはすでにリクエスト済みです。",
  "requests.error.limit":
    "このライブラリで進行中のリクエストが上限に達しています。いくつか終わるのを待つか、取り下げてください。",
  "requests.error.failed": "リクエストを送信できませんでした。",
  "requests.error.unanswered":
    "サーバーから時間内に応答がなく、リクエストは受け付けられた可能性があります。再送信する前にリクエスト一覧を確認してください。",
  "requests.state.pending": "承認待ち",
  "requests.state.queued": "承認済み、ワーカー待ち",
  "requests.state.claimed": "取得中",
  "requests.state.delivering": "配信中",
  "requests.state.publishing": "ライブラリに追加中",
  "requests.state.succeeded": "ライブラリに追加済み",
  "requests.state.notFound": "見つかりません",
  "requests.state.failed": "失敗",
  "requests.state.refused": "却下",
  "requests.state.cancelled": "キャンセル",
  "requests.state.expired": "断念",
  "requests.state.merged": "別のリクエストに統合",
  "requests.state.withdrawn": "取り下げ済み",
  "requests.none": "まだ何もリクエストしていません。",
  "requests.search": "アルバムを検索",
  "requests.withdraw": "取り下げる",
  "requests.withdrawFailed": "リクエストを取り下げられませんでした。",
  "requests.inLibrary": "{library} 内",
  "requests.yourNote": "メモ: {note}",
};
