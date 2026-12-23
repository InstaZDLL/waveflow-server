// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "ファイルに含まれていないジャンルと最初の発売日を、各アルバムに対応するリリースから補います。ファイルが変更されることはなく、タグが常に優先されます。",
  "mb.givesCredits":
    "リリースの曲と対応付けられたトラックには MusicBrainz にあるクレジットも付き、プロパティに表示されます。",
  "mb.givesCovers":
    "カバーのないアルバムには、Cover Art Archive にそのリリース（なければリリースグループ）の表カバーがあれば、それが付きます。ファイルにカバーが見つかれば、常にそちらが使われます。",
  "mb.notYours":
    "補う内容を決められるのは、このライブラリの所有者と管理者だけです。",
  "mb.enrol": "このライブラリを MusicBrainz と照合する",
  "mb.enrolDetail":
    "各アルバムのタイトルとアーティストを musicbrainz.org に 1 秒に 1 回ずつ送信します。あなた自身や再生内容に関する情報は送信しません。",
  "mb.unavailable":
    "このサーバーでは無効です。管理者が WAVEFLOW_MUSICBRAINZ で許可できます。",
  "mb.fillsNothing":
    "このサーバーはジャンルも日付もカバーもクレジットも補いません。現時点でアルバムを承認しても何も変わりません。",
  "mb.autoApply": "このサーバーは確実な一致を自動で適用します。",
  "mb.filters": "一致の結果",
  "mb.state.confident": "確実",
  "mb.state.pending": "要確認",
  "mb.state.applied": "適用済み",
  "mb.state.rejected": "却下済み",
  "mb.state.no_match": "見つからない",
  "mb.reason.noLongerConfident":
    "内容が変わり、このリリースとの一致が確実ではなくなりました。",
  "mb.reason.datedEarlier":
    "ファイルの年がこの作品の発売より前です。同じタイトルの別の作品かもしれません。",
  "mb.status.accepting": {
    one: "承認済みのアルバムがあと {count} 枚、適用を待っています。",
    other: "承認済みのアルバムがあと {count} 枚、適用を待っています。",
  },
  "mb.status.running": "照合中: {total} 枚中 {done} 枚。",
  "mb.status.unreachable":
    "MusicBrainz から応答がありませんでした。残りは後で問い合わせます。",
  "mb.status.asked": "受け付けました。スキャンが終わり次第始まります。",
  "mb.status.left": {
    one: "未照合のアルバムが {count} 枚あります。",
    other: "未照合のアルバムが {count} 枚あります。",
  },
  "mb.status.done": {
    one: "{count} 枚のアルバムを照合しました。",
    other: "{count} 枚のアルバムを照合しました。",
  },
  "mb.run": "今すぐ照合",
  "mb.acceptAll": "すべて承認",
  "mb.confirmAcceptAll": {
    one: "確認: {count} 枚のアルバムを承認",
    other: "確認: {count} 枚のアルバムを承認",
  },
  "mb.empty": "ここにアルバムはありません。",
  "mb.more": "さらに表示",
  "mb.tracks": { one: "{count} 曲", other: "{count} 曲" },
  "mb.paired": {
    one: "{count} 曲中 {paired} 曲が一致",
    other: "{count} 曲中 {paired} 曲が一致",
  },
  "mb.openRelease": "「{title}」を MusicBrainz で見る",
  "mb.gave": "欠けている項目を補う内容: {facts}",
  "mb.wouldGive": "欠けている項目に追加される内容: {facts}",
  "mb.credits": "トラックのクレジット",
  "mb.givesNothing": "このリリースから補うものはありません",
  "mb.score": "一致度 {score}",
  "mb.namedByFiles": "ファイルに記載",
  "mb.nothingFound": "MusicBrainz では見つかりませんでした",
  "mb.outdated": "照合後にアルバムが変わりました。",
  "mb.accepting": "承認済み、順番待ち",
  "mb.accept": "承認",
  "mb.reject": "却下",
  "mb.undo": "元に戻す",
  "mb.retry": "もう一度探す",
  "mb.failed": "うまくいきませんでした。もう一度お試しください。",
  "mb.off": "MusicBrainz は、このサーバーまたはこのライブラリでは無効です。",
  "mb.unfit":
    "MusicBrainz にこのリリースがなくなったか、このアルバムに含まれる曲がありません。もう一度探すと別のリリースが見つかるかもしれません。",
  "mb.unreachable":
    "MusicBrainz から応答がありませんでした。しばらくしてからお試しください。",
  "mb.moved":
    "このアルバムはその間に変わっていました。現在の状態を表示しています。",
  "mb.kinds": "照合する対象",
  "mb.kind.albums": "アルバム",
  "mb.kind.artists": "アーティスト",
  "mb.state.accepted": "承認済み",
  "mb.artists.detail":
    "アーティストが自動で承認されることはありません。同じ名前のバンドが複数あることがあるためです。承認する前に、同名のアーティストと区別できる情報を確認してください。",
  "mb.artists.empty": "ここにアーティストはいません。",
  "mb.artists.more": "さらに表示",
  "mb.artists.evidence": {
    one: "一致した {count} 枚のアルバムにこのアーティストがクレジット",
    other: "一致した {count} 枚のアルバムにこのアーティストがクレジット",
  },
  "mb.artists.byName": "名前だけで検索",
  "mb.artists.open": "「{name}」を MusicBrainz で見る",
  "mb.artists.acceptCredited": "アルバムで裏付けられたものを承認",
  "mb.artists.confirmAcceptCredited": {
    one: "確認: {count} 組のアーティストを承認",
    other: "確認: {count} 組のアーティストを承認",
  },
  "mb.artists.unfit":
    "MusicBrainz にこのアーティストがなくなりました。もう一度探すと別のアーティストが見つかるかもしれません。",
  "mb.artists.moved":
    "このアーティストはその間に変わっていました。現在の状態を表示しています。ファイルが変わった場合は、もう一度探してください。",
  "mb.artists.batchMoved":
    "アルバムが裏付けるアーティストがその間に変わりました。数を確認して、もう一度確定してください。",
};
