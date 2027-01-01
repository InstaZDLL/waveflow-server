// Podcast subscriptions and episodes.
import type { TranslationValue } from "..";
import type { podcasts as en } from "../en/podcasts";

export const podcasts: Record<keyof typeof en, TranslationValue> = {
  "podcasts.detail": "このサーバーで登録中の番組。すべてのアカウントで聴けます",
  "podcasts.off":
    "このサーバーではポッドキャストがオフになっています。これまでに保存したものは引き続き利用できますが、新しいものは取得されません。",
  "podcasts.url": "フィードのアドレス",
  "podcasts.shared":
    "すべてのアカウントに表示されます。このサーバーの誰もが番組を見られ、ダウンロードされたエピソードを再生できます。フィードのアドレスを見られるのは管理者だけです。",
  "podcasts.subscribe": "登録",
  "podcasts.refresh": "すべてのフィードを更新",
  "podcasts.refreshing": "フィードを取得し直しています。",
  "podcasts.reload": "再読み込み",
  "podcasts.empty": "ポッドキャストはまだありません。",
  "podcasts.emptyDetail":
    "管理者がここで番組のフィードを登録します。サーバーがエピソードをダウンロードし、このサーバーのすべてのアカウントで聴けるようになります。",
  "podcasts.addFirst": "最初のポッドキャストを追加",
  "podcasts.channels": "番組",
  "podcasts.showing": "{title}のエピソードを表示しています。",
  "podcasts.noEpisodes": "このフィードにはエピソードがありません。",
  "podcasts.episodes": {
    one: "{count}エピソード",
    other: "{count}エピソード",
  },
  "podcasts.failed": "前回の取得に失敗しました：{reason}",
  "podcasts.open": "エピソード",
  "podcasts.hide": "非表示",
  "podcasts.unsubscribe": "登録解除",
  "podcasts.actions": "{name}の操作",
  "podcasts.download": "ダウンロード",
  "podcasts.play": "{title}を再生",
  "podcasts.pause": "{title}を一時停止",
  "podcasts.resumeAt": "{time}から再開",
  "podcasts.left": "残り{time}",
  "podcasts.finished": "再生済み",
  "podcasts.status.new": "未ダウンロード",
  "podcasts.status.downloading": "ダウンロード中",
  "podcasts.status.waiting": "ダウンロード待ち",
  "podcasts.status.downloadingPart": "ダウンロード中 · {progress}",
  "podcasts.status.completed": "再生可能",
  "podcasts.status.error": "ダウンロード失敗",
  "podcasts.status.deleted": "削除済み",
  "podcasts.conflict": "このフィードはすでにこのサーバーに登録されています。",
  "podcasts.refused":
    "フィードを取得または読み込めなかったか、このサーバーから接続できないアドレスです。",
  "podcasts.subscribeError": "フィードを追加できませんでした。",
  "podcasts.mutationError": "うまくいきませんでした。もう一度お試しください。",
  "podcasts.playbackError": "このエピソードを再生できませんでした。",
  // Downloads asked by any account (RFC-035).
  "podcasts.removeDownload": "ダウンロードを削除",
  "podcasts.download.share":
    "あなたのダウンロードは {limit} のうち {used} を使用しています。",
  "podcasts.download.held": "あなたのダウンロードは {used} を使用しています。",
  "podcasts.download.accountFull":
    "あなたのダウンロードは、1つのアカウントに許された容量をすべて使っています。空きを作るには、どれかを削除してください。",
  "podcasts.download.listenersFull":
    "このサーバーにはダウンロード用の空きがもうありません。ダウンロードが削除されると空きが戻ります。",
  "podcasts.download.busy":
    "ダウンロード待ちのエピソードが多すぎます。しばらくしてからもう一度お試しください。",
  "podcasts.download.hourSpent":
    "1時間に許されるダウンロードの回数に達しました。後でもう一度お試しください。",
  "podcasts.download.gone": "このエピソードはもうダウンロードできません。",
  "podcasts.download.notRemoved":
    "ダウンロードを今は削除できませんでした。もう一度お試しください。",
  "podcasts.download.noCopy":
    "このエピソードには、削除できるダウンロードがもうありません。",
  "podcasts.error.shareExceeded":
    "ダウンロード用の残り容量に収まりませんでした",
  // The directory (RFC-034).
  "podcasts.discover": "見つける",
  "podcasts.discover.browse": "ディレクトリで番組を探す",
  "podcasts.discover.chart": "人気の番組：{country}",
  "podcasts.discover.resultsFor": "「{term}」で見つかった番組",
  "podcasts.discover.detail":
    "Apple Podcasts のディレクトリから取得します。問い合わせるのはこのサーバーで、ブラウザーではありません。",
  "podcasts.discover.search": "番組を検索",
  "podcasts.discover.find": "検索",
  "podcasts.discover.genre": "ジャンル",
  "podcasts.discover.allGenres": "すべてのジャンル",
  "podcasts.discover.backToChart": "ランキングに戻る",
  "podcasts.discover.shared":
    "登録すると、このサーバーの全員に番組が追加されます。",
  "podcasts.discover.listener":
    "エピソードは、管理者がダウンロードした後に再生できます。",
  "podcasts.discover.added":
    "{title} はこのサーバーで、すべてのアカウント向けにフォローされました。",
  "podcasts.discover.loading": "ディレクトリに問い合わせ中…",
  "podcasts.discover.none": "番組が見つかりませんでした。",
  "podcasts.discover.results": "ディレクトリの番組",
  "podcasts.discover.explicit": "露骨な表現",
  "podcasts.discover.open": "開く",
  "podcasts.discover.openNamed": "{title} を開く",
  "podcasts.discover.subscribeTo": "{title} を登録",
  "podcasts.discover.subscribing": "登録中…",
  "podcasts.discover.retry": "再試行",
  "podcasts.discover.busy":
    "ディレクトリへの問い合わせが多すぎます。少ししてからもう一度お試しください。",
  "podcasts.discover.hourSpent":
    "この 1 時間はこれ以上ポッドキャストを追加できません。後でもう一度お試しください。",
  "podcasts.discover.full":
    "ポッドキャストのリストがいっぱいです。先に管理者が 1 つ削除する必要があります。",
  "podcasts.discover.accountFull":
    "1 つのアカウントで追加できる上限に達しました。",
  "podcasts.discover.changed":
    "追加中に番組のフィードが変わりました。もう一度お試しください。",
  "podcasts.discover.gone": "この番組はもうディレクトリにありません。",
  "podcasts.discover.unreached": "ディレクトリから応答がありませんでした。",
  // Its genres, as the directory names them.
  "podcasts.genre.arts": "アート",
  "podcasts.genre.comedy": "コメディ",
  "podcasts.genre.education": "教育",
  "podcasts.genre.kids": "キッズ／ファミリー",
  "podcasts.genre.tvFilm": "テレビ／映画",
  "podcasts.genre.music": "ミュージック",
  "podcasts.genre.religion": "宗教／スピリチュアル",
  "podcasts.genre.technology": "テクノロジー",
  "podcasts.genre.business": "ビジネス",
  "podcasts.genre.society": "社会／文化",
  "podcasts.genre.fiction": "フィクション",
  "podcasts.genre.history": "歴史",
  "podcasts.genre.trueCrime": "犯罪ドキュメンタリー",
  "podcasts.genre.news": "ニュース",
  "podcasts.genre.leisure": "レジャー",
  "podcasts.genre.government": "行政",
  "podcasts.genre.health": "健康／フィットネス",
  "podcasts.genre.science": "科学",
  "podcasts.genre.sports": "スポーツ",
};
