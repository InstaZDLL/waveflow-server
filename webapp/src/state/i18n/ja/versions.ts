// The versions of a track, and a library's duplicates (RFC-036).
import type { TranslationValue } from "..";
import type { versions as en } from "../en/versions";

export const versions: Record<keyof typeof en, TranslationValue> = {
  "versions.mark": {
    one: "{count} 個のバージョン",
    other: "{count} 個のバージョン",
  },
  "versions.title": "バージョン",
  "versions.note":
    "同じ録音が複数のファイルにあります。そのうちの 1 つが、一覧に表示されるトラックを代表します。ほかのファイルは、それぞれのリンクや、それらを含むプレイリストから引き続き再生できます。",
  "versions.standing": "表示中",
  "versions.pinned": "固定",
  "versions.received": "受信",
  "versions.filed": "ディスク上",
  "versions.pin": "これを表示",
  "versions.unpin": "固定を解除",
  "versions.pinFailed": "選択を保存できませんでした。",
  "versions.loadError": "バージョンを読み込めませんでした。",
  "duplicates.total": {
    one: "複数のバージョンを持つトラックが {count} 件",
    other: "複数のバージョンを持つトラックが {count} 件",
  },
  "duplicates.nothing": "複数のバージョンを持つトラックはありません。",
  "duplicates.note":
    "各グループは、複数のファイルにある 1 つの録音です。バージョンを固定すると、すべての一覧でそのバージョンが表示されます。ここで削除できるのはサーバーが受信したファイルだけで、ディスクに置かれたファイルや、トラックの最後のバージョンは削除できません。",
  "duplicates.notYours":
    "ライブラリの重複を表示できるのは、所有者と管理者だけです。",
  "duplicates.exact": "同一のバイト",
  "duplicates.more": "さらに表示",
  "duplicates.delete": "ファイルを削除",
  "duplicates.confirmTitle": "このファイルを削除しますか？",
  "duplicates.confirmBody":
    "ファイルとそのトラックは削除され、復元されません。同じファイルを再度送信すると、新しいトラックになります。",
  "duplicates.cost":
    "すべてのアカウントで、次のものも一緒に削除されます: {list}。残るバージョンには引き継がれません。",
  "duplicates.cost.favorites": {
    one: "お気に入り {count} 件",
    other: "お気に入り {count} 件",
  },
  "duplicates.cost.ratings": {
    one: "評価 {count} 件",
    other: "評価 {count} 件",
  },
  "duplicates.cost.playlists": {
    one: "プレイリスト項目 {count} 件",
    other: "プレイリスト項目 {count} 件",
  },
  "duplicates.costNone":
    "このバージョンには何も設定されていません。お気に入りも、評価も、プレイリスト項目もありません。",
  "duplicates.blocked.last":
    "これはトラックの唯一のバージョンです。ここからは削除できません。",
  "duplicates.blocked.upload":
    "同じファイルのアップロードが進行中です。完了してからもう一度お試しください。",
  "duplicates.blocked.expired":
    "同じファイルのアップロードが期限切れになっています。削除時にまずそれを片付け、できない場合は削除が拒否されます。",
  "duplicates.blocked.publishing":
    "ワーカーがこのファイルを公開しています。完了してからもう一度お試しください。",
  "duplicates.confirm": "削除",
  "duplicates.deleted": "削除しました。",
  "duplicates.took": "一緒に削除されたもの: {list}。",
  "duplicates.deletedPending":
    "トラックは削除されました。ディスクがまだファイルを解放していません。サーバーが自動的に再試行します。",
  "duplicates.deletedLeft":
    "トラックは削除されました。サーバーはこのファイルの削除を再試行しません。ファイルがディスクに残っている可能性があります。",
  "duplicates.refused":
    "削除されませんでした: ライブラリのスキャン中、最後のバージョン、またはファイルが使用中です。しばらくしてからもう一度お試しください。",
  "duplicates.unavailable":
    "ディスクが応答しませんでした。何も削除されていません。もう一度お試しください。",
  "duplicates.gone":
    "このファイルはここからは削除できなくなりました。すでに存在しないか、サーバーが受信したファイルではなくなっています。",
  "duplicates.failed": "ファイルを削除できませんでした。",
  "duplicates.previewFailed":
    "削除によって失われるものを読み取れませんでした。",
};
