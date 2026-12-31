// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.libraries": "ライブラリ",
  "admin.libraryName": "ライブラリ名",
  "admin.libraryPath": "サーバー上のフォルダの絶対パス",
  "admin.registering": "登録しています…",
  "admin.register": "登録してスキャン",
  "admin.scan": "今すぐスキャン",
  "admin.accounts": "アカウント",
  "admin.webPassword": "Web パスワード（12文字以上）",
  "admin.creating": "作成しています…",
  "admin.oidcSubjectOptional": "{provider} での識別子(任意)",
  "admin.passwordsOff":
    "パスワードは無効です。このアカウントは {provider} でサインインします。今すぐリンクするには識別子を入力するか、作成後に招待を送ってください。",
  "admin.unlinkedBeforeSwitch":
    "{provider} にリンクされていないアカウント: {names}。パスワードを無効にすると、リンクされるまでこれらのアカウントはサインインできません。",
  "admin.unlinked":
    "{provider} にリンクされておらず、サインインできないアカウント: {names}。それぞれに招待を送ってください。",
  "admin.methodsError":
    "このサーバーがパスワードを受け付けるか確認できなかったため、まだアカウントを作成できません。",
  "admin.methodsRetry": "再試行",
  "admin.create": "アカウントを作成",
  "admin.enable": "有効にする",
  "admin.disable": "無効にする",
  "admin.currentAccount": "使用中のアカウントは無効にできません",
  "admin.libraryError": "ライブラリのパスを登録できませんでした。",
  "admin.accountError": "アカウントを作成できませんでした。",
  "admin.statusError": "アカウントの状態を変更できませんでした。",
  "admin.accountDelete": "アカウントを削除",
  "admin.accountDeleteWarning":
    "{username} を削除すると、アカウントとその持ち物（プレイリスト、お気に入り、評価、履歴、共有、デバイス、トークン）がすべて消えます。元には戻せません。無効化ならすべて残ります。",
  "admin.accountDeleteConfirm": "{username} を削除",
  "admin.accountDeleteOwnsLibrary":
    "このアカウントはライブラリを所有しており、一緒に消えてしまいます。代わりに無効化してください。",
  "admin.accountDeleteError": "アカウントを削除できませんでした。",
  "admin.scanError": "スキャンを開始できませんでした。",
  "admin.scanQueued": "スキャン {id} を待機列に追加しました。",
  "admin.initialScan": "初回スキャン {id} を待機列に追加しました。",
  "admin.scanning": "スキャン中",
  "admin.nowPlaying": "いま再生中",
  "admin.nobodyListening": "いま聴いている人はいません。",
  "admin.transcoding": "トランスコード",
  "admin.transcodingOpen": "利用可能",
  "admin.transcodingFull": "枠がすべて使用中",
  "admin.transcodingUnavailable": "利用不可",
  "admin.transcodingOriginals":
    "このサーバーはトランスコードできません。クライアントがどの形式を求めても、リスナーには元のファイルが届きます。",
  "admin.transcodingRefused":
    "実行中のトランスコードが終わるまで、新しいトランスコードは拒否されます。元のファイルと、トランスコードキャッシュにすでにあるものは引き続き再生できます。",
  "admin.transcodingActive": "実行中",
  "admin.transcodingCount": "{active} / {limit}",
  "admin.transcodingPerAccount": "アカウントごと",
  "admin.transcodingPerAccountLimit": {
    one: "同時に{count}件",
    other: "同時に{count}件",
  },
  "admin.transcodingFormats": "出力形式",
  "admin.transcodingError": "トランスコードの状態を読み取れませんでした。",
  "admin.tokens": "{username}の API トークン",
  "admin.tokenName": "用途",
  "admin.tokenCreate": "発行",
  "admin.tokenOnce":
    "今すぐコピーしてください。表示されるのはこの1回限りです：",
  "admin.tokenError": "トークンを発行できませんでした。",
  "admin.tokenRevoke": "無効化",
  "admin.tokenUsed": "使用済み",
  "admin.tokenUnused": "未使用",
  "admin.tokenNone": "このアカウントにトークンはありません。",
  "admin.members": "このライブラリを見られるユーザー",
  "admin.memberRole": "役割",
  "admin.memberRemove": "外す",
  "admin.memberOwner": "オーナー（変更不可）",
  "admin.memberAdd": "アクセス権を付与",
  "admin.memberChoose": "アカウントを選択…",
  "admin.memberError": "メンバーを変更できませんでした。",
  "admin.roleAdmin": "管理者",
  "admin.roleUser": "ユーザー",
  "admin.roleOwner": "オーナー",
  "admin.roleManager": "マネージャー",
  "admin.roleListener": "リスナー",
  "admin.accountLibraries": {
    one: "ライブラリ{count}件",
    other: "ライブラリ{count}件",
  },
  "admin.manage": "名前、フォルダ、削除",
  "admin.rename": "名前",
  "admin.path": "サーバー上のフォルダ",
  "admin.followLinks": "リンク先がライブラリ内にあるシンボリックリンクをたどる",
  "admin.watch":
    "フォルダを監視して、変更をスキャンする（ほかのマシンが変更するネットワーク共有ではオフ）",
  "admin.acceptsUploads":
    "アップロードを受け付ける: オーナーとマネージャーがここにファイルを追加できます。サーバーはこのフォルダーに書き込むため、書き込み可能である必要があります(Docker では :ro なしでマウント)",
  "admin.fileFromDisk":
    "スキャンのたびに整理する: 未整理のトラックはディスクと同じ構成のフォルダーに、受信したファイルはそのアルバムの隣に入ります。フォルダーから外したトラックは再び整理されます。手動で整理する場合はオフにしてください。ライブラリのルート直下にあるファイルは「未整理」に残ります",
  "admin.save": "保存",
  "admin.saved": "保存しました。",
  "admin.savedScan": "保存しました。スキャン {id} を待機列に追加しました。",
  "admin.saveError":
    "変更を保存できませんでした。フォルダはサーバー上に存在し、シンボリックリンクではない必要があります。",
  "admin.notWritable":
    "サーバーはこのライブラリのフォルダーに書き込めないため、何も保存されませんでした。サーバーを実行するアカウントにライブラリのルートと、既にある場合は .waveflow-managed フォルダーへの書き込み権限を与え、コンテナーでは :ro を付けずにマウントしてください。",
  "admin.saveBusy":
    "ライブラリをスキャン中か、ほかのライブラリがすでにそのフォルダを使っています。スキャンが終わってから、もう一度お試しください。",
  "admin.delete": "このライブラリを削除",
  "admin.deleteNote":
    "すべてのメンバーについて、このライブラリをカタログから削除します。曲、アルバム、アーティストと、それらのプレイリスト内の項目、お気に入り、再生記録も削除されます。ディスク上のファイルには一切触れません。確認のため、ライブラリ名を入力してください。",
  "admin.deleteConfirm": "確認のためのライブラリ名",
  "admin.deleteButton": "完全に削除",
  "admin.deleted": "{name}を削除しました。{tracks}曲がカタログから外れました。",
  "admin.deleteError": "ライブラリを削除できませんでした。",
  "scan.connecting": "最初の進行状況を待っています…",
  "scan.queued": "待機中",
  "scan.running": "スキャン中",
  "scan.completed": "完了",
  "scan.failed": "失敗",
  "scan.progress": "スキャンの進行状況",
  "scan.counted": "{processed} / {total} ファイル",
  "scan.tally":
    "追加 {added} · 更新 {updated} · 移動 {moved} · 変更なし {skipped} · エラー {errors}",
  "scan.lost":
    "進行状況のストリームを開けませんでした。スキャン自体には影響ありません。",
  "scan.leftOut": "除外 {excluded} · たどらなかったリンク {links}",
  "manage.sections": "管理のセクション",
  "manage.overview": "概要",
  "manage.librariesDetail":
    "このサーバーが読み込むフォルダ、そのスキャン、閲覧できる人",
  "manage.accountsDetail": "このサーバーにサインインできる人と、その方法",
  "manage.newAccount": "新しいアカウント",
  "manage.activityDetail":
    "いま誰が聴いているか、サーバーがどれだけトランスコードしているか",
  "overview.detail": "このライブラリで対応が必要なことと、サーバーの状態",
  "overview.lastScan": "最後のスキャン：{when}",
  "overview.neverScanned": "未スキャン",
  "overview.notCompared": "MusicBrainz と照合していません",
  "maintenance.none":
    "このライブラリには、メンテナンス権限のある項目がありません。",
  "missing.total": {
    one: "スキャンで見つからなくなったファイル：{count}件",
    other: "スキャンで見つからなくなったファイル：{count}件",
  },
  "missing.nothing":
    "すべてのファイルが、カタログの想定どおりの場所にあります。",
  "missing.notYours":
    "このライブラリの見つからないファイルを見られるのは、オーナーとマネージャー、管理者だけです。",
  "missing.note":
    "これらの曲は、カタログから削除するまで、お気に入り、プレイリスト内の項目、再生記録とともに残ります。その前にファイルが戻れば、曲の情報もそのまま保たれます。カタログから削除しても、しばらくの間は元に戻せます。その後は、曲と、すべてのメンバーの関連データが完全に削除されます。",
  "missing.since": "{date}から見つかりません",
  "missing.cost":
    "プレイリスト {playlists} · お気に入り {favorites} · 再生 {plays}",
  "missing.select": "{title}を選択",
  "missing.purgeSelected": "選択した項目をカタログから削除（{count}）",
  "missing.purgeAll": "すべてカタログから削除",
  "missing.confirm": "確認：{count}件をカタログから削除",
  "missing.purged": {
    one: "{count}曲をカタログから削除しました。",
    other: "{count}曲をカタログから削除しました。",
  },
  "missing.scanning":
    "ライブラリをスキャン中です。スキャンが終わってから、もう一度お試しください。",
  "missing.failed":
    "カタログから削除できませんでした。もう一度お試しください。",
  "missing.more": "さらに表示",
  "missing.purgedUntil": {
    one: "{count}曲をカタログから削除しました。{date}まで元に戻せます。",
    other: "{count}曲をカタログから削除しました。{date}まで元に戻せます。",
  },
  "missing.purgedTitle": {
    one: "カタログから削除済み・まだ復元可能（{count}）",
    other: "カタログから削除済み・まだ復元可能（{count}）",
  },
  "missing.purgedNote":
    "データはまだ失われていません。復元した曲は、関連するすべてのデータとともに「見つからないファイル」の一覧に戻ります。ファイルが戻ってきた場合は、その曲が自動的に復元されます。",
  "missing.deletedAfter": "{date}を過ぎると完全に失われます",
  "missing.restore": "復元",
  "missing.restoreOne": "{title}を復元",
  "missing.restoreAll": "すべて復元",
  "missing.restored": {
    one: "{count}曲を復元しました。",
    other: "{count}曲を復元しました。",
  },
  "missing.restoreFailed": "復元できませんでした。もう一度お試しください。",
  // The update check (RFC-028).
  "update.askTitle": "新しいバージョンを確認しますか？",
  "update.askBody":
    "このサーバーは 1 日 1 回 download.waveflow.app に最新バージョンを問い合わせ、新しいものが出たら管理者に知らせることができます。リクエストに含まれるのはこのサーバーのバージョンだけです。あとで「管理 › アップデート」から変更できます。",
  "update.askYes": "1 日 1 回確認する",
  "update.askNo": "確認しない",
  "update.title": "WaveFlow Server {version} が利用可能です",
  "update.current": "このサーバーは {current} で動作しています。",
  "update.howTo":
    "Docker の場合は新しいイメージを取得してコンテナを作り直してください。アーカイブの場合は新しいものをダウンロードしてフォルダーを置き換え、データフォルダーは残してください。",
  "update.notes": "リリースノートとダウンロード",
  "update.later": "あとで",
  "update.dismiss": "このバージョンを今後表示しない",
  "update.panel": "アップデート",
  "update.enabled":
    "このサーバーは 1 日 1 回 download.waveflow.app で新しいバージョンを確認します。",
  "update.disabled": "このサーバーは新しいバージョンを確認しません。",
  "update.policyOn": "WAVEFLOW_UPDATE_CHECK=on で有効になっています。",
  "update.policyOff": "WAVEFLOW_UPDATE_CHECK=off で無効になっています。",
  "update.turnOn": "1 日 1 回確認する",
  "update.turnOff": "確認をやめる",
  "update.lastChecked": "最終確認：{when}。",
  "update.failed": "前回の確認ではバージョン一覧を読み込めませんでした。",
  "update.upToDate": "{current} が最新バージョンです。",
  "update.available": "{version} が利用可能です。",
  "update.saveError": "設定を保存できませんでした。",
  "update.never": "まだ確認していません。",
};
