// Administration, scans, maintenance and missing files.
import type { TranslationValue } from "..";
import type { admin as en } from "../en/admin";

export const admin: Record<keyof typeof en, TranslationValue> = {
  "admin.libraries": "보관함",
  "admin.libraryName": "보관함 이름",
  "admin.libraryPath": "서버 폴더의 절대 경로",
  "admin.registering": "등록 중…",
  "admin.register": "등록 후 스캔",
  "admin.scan": "지금 스캔",
  "admin.accounts": "계정",
  "admin.webPassword": "웹 비밀번호, 최소 12자",
  "admin.creating": "만드는 중…",
  "admin.oidcSubjectOptional": "{provider}에서의 식별자 (선택)",
  "admin.passwordsOff":
    "비밀번호가 꺼져 있습니다. 이 계정은 {provider}(으)로 로그인합니다. 지금 연결하려면 식별자를 입력하거나, 만든 뒤 초대를 보내세요.",
  "admin.unlinkedBeforeSwitch":
    "{provider}에 연결되지 않은 계정: {names}. 비밀번호를 끄면 이 계정들은 연결될 때까지 로그인할 수 없습니다.",
  "admin.unlinked":
    "{provider}에 연결되지 않아 로그인할 수 없는 계정: {names}. 각 계정에 초대를 보내세요.",
  "admin.methodsError":
    "이 서버가 비밀번호를 받는지 확인할 수 없어 아직 계정을 만들 수 없습니다.",
  "admin.methodsRetry": "다시 시도",
  "admin.create": "계정 만들기",
  "admin.enable": "사용",
  "admin.disable": "사용 중지",
  "admin.currentAccount": "현재 로그인한 계정은 사용 중지할 수 없어요",
  "admin.libraryError": "보관함 경로를 등록할 수 없어요.",
  "admin.accountError": "계정을 만들 수 없어요.",
  "admin.statusError": "계정 상태를 바꿀 수 없어요.",
  "admin.accountDelete": "계정 삭제",
  "admin.accountDeleteWarning":
    "{username}을(를) 삭제하면 계정과 그 계정의 모든 것(재생목록, 즐겨찾기, 평점, 기록, 공유, 기기, 토큰)이 지워져요. 되돌릴 수 없어요. 비활성화하면 모두 남아요.",
  "admin.accountDeleteConfirm": "{username} 삭제",
  "admin.accountDeleteOwnsLibrary":
    "이 계정은 라이브러리를 소유하고 있어 함께 사라져요. 대신 비활성화하세요.",
  "admin.accountDeleteError": "계정을 삭제할 수 없어요.",
  "admin.scanError": "스캔을 시작할 수 없어요.",
  "admin.scanQueued": "스캔 {id}이(가) 대기열에 추가됐어요.",
  "admin.initialScan": "첫 스캔 {id}이(가) 대기열에 추가됐어요.",
  "admin.scanning": "스캔 진행 중",
  "admin.nowPlaying": "지금 재생 중",
  "admin.nobodyListening": "지금 듣고 있는 사람이 없어요.",
  "admin.transcoding": "트랜스코딩",
  "admin.transcodingOpen": "사용 가능",
  "admin.transcodingFull": "모든 슬롯 사용 중",
  "admin.transcodingUnavailable": "사용 불가",
  "admin.transcodingOriginals":
    "이 서버는 트랜스코딩할 수 없어요. 클라이언트가 어떤 형식을 요청하든 모든 청취자는 원본 파일을 받아요.",
  "admin.transcodingRefused":
    "진행 중인 트랜스코딩이 끝날 때까지 새 트랜스코딩은 거부돼요. 원본 파일과 트랜스코딩 캐시에 이미 있는 것은 계속 재생돼요.",
  "admin.transcodingActive": "실행 중",
  "admin.transcodingCount": "{limit}개 중 {active}개",
  "admin.transcodingPerAccount": "계정당",
  "admin.transcodingPerAccountLimit": {
    one: "한 번에 {count}개",
    other: "한 번에 {count}개",
  },
  "admin.transcodingFormats": "출력 형식",
  "admin.transcodingError": "트랜스코딩 상태를 읽을 수 없어요.",
  "admin.tokens": "{username}의 API 토큰",
  "admin.tokenName": "어디에 쓰나요?",
  "admin.tokenCreate": "발급",
  "admin.tokenOnce":
    "지금 복사하세요. 이번 한 번만 표시되고 다시는 볼 수 없어요:",
  "admin.tokenError": "토큰을 발급할 수 없어요.",
  "admin.tokenRevoke": "폐기",
  "admin.tokenUsed": "사용한 적 있음",
  "admin.tokenUnused": "사용한 적 없음",
  "admin.tokenNone": "이 계정에는 토큰이 없어요.",
  "admin.members": "이 보관함을 볼 수 있는 사람",
  "admin.memberRole": "역할",
  "admin.memberRemove": "제거",
  "admin.memberOwner": "소유자, 변경 불가",
  "admin.memberAdd": "접근 권한 부여",
  "admin.memberChoose": "계정 선택…",
  "admin.memberError": "멤버 권한을 바꿀 수 없어요.",
  "admin.roleAdmin": "관리자",
  "admin.roleUser": "사용자",
  "admin.roleOwner": "소유자",
  "admin.roleManager": "매니저",
  "admin.roleListener": "청취자",
  "admin.accountLibraries": {
    one: "보관함 {count}개",
    other: "보관함 {count}개",
  },
  "admin.manage": "이름, 폴더, 삭제",
  "admin.rename": "이름",
  "admin.path": "서버의 폴더",
  "admin.followLinks": "대상이 보관함 안에 있는 심볼릭 링크 따라가기",
  "admin.watch":
    "폴더를 감시하고 바뀐 내용 스캔하기 (다른 기기에서 변경하는 네트워크 공유 폴더라면 끄세요)",
  "admin.acceptsUploads":
    "업로드 허용: 소유자와 매니저가 여기에 파일을 추가할 수 있어요. 서버가 이 폴더에 파일을 쓰므로 쓰기가 가능해야 해요(Docker에서는 :ro 없이 마운트하세요)",
  "admin.fileFromDisk":
    "스캔할 때마다 정리: 정리되지 않은 트랙은 디스크와 같은 구조의 폴더로, 받은 파일은 해당 앨범 옆으로 들어갑니다. 폴더에서 뺀 트랙은 다시 정리됩니다. 직접 정리하려면 끄세요. 라이브러리 루트에 바로 있는 파일은 ‘미분류’에 남습니다",
  "admin.save": "저장",
  "admin.saved": "저장했어요.",
  "admin.savedScan": "저장했어요. 스캔 {id}이(가) 대기열에 추가됐어요.",
  "admin.saveError":
    "변경 사항을 저장할 수 없어요. 폴더는 서버에 있어야 하고 심볼릭 링크가 아니어야 해요.",
  "admin.notWritable":
    "서버가 이 라이브러리 폴더에 쓸 수 없어 아무것도 저장되지 않았습니다. 서버를 실행하는 계정에 라이브러리 루트와, 이미 있다면 .waveflow-managed 폴더의 쓰기 권한을 주고, 컨테이너에서는 :ro 없이 마운트하세요.",
  "admin.saveBusy":
    "보관함을 스캔하는 중이거나 다른 보관함이 이미 그 폴더를 쓰고 있어요. 스캔이 끝나면 다시 시도하세요.",
  "admin.delete": "이 보관함 삭제",
  "admin.deleteNote":
    "모든 멤버의 카탈로그에서 이 보관함을 없애요. 곡, 앨범, 아티스트와 함께 그에 딸린 플레이리스트 항목, 즐겨찾기, 재생 기록도 모두 사라져요. 디스크의 파일은 건드리지 않아요. 확인하려면 보관함 이름을 입력하세요.",
  "admin.deleteConfirm": "확인용 보관함 이름",
  "admin.deleteButton": "완전히 삭제",
  "admin.deleted":
    "{name} 보관함을 삭제했어요. 카탈로그에서 {tracks}곡이 빠졌어요.",
  "admin.deleteError": "보관함을 삭제할 수 없어요.",
  "scan.connecting": "첫 진행 상황을 기다리는 중…",
  "scan.queued": "대기 중",
  "scan.running": "스캔 중",
  "scan.completed": "완료",
  "scan.failed": "실패",
  "scan.progress": "스캔 진행률",
  "scan.counted": "파일 {total}개 중 {processed}개",
  "scan.tally":
    "추가 {added} · 업데이트 {updated} · 이동 {moved} · 변경 없음 {skipped} · 오류 {errors}",
  "scan.lost": "진행 상황을 불러올 수 없어요. 스캔 자체에는 영향이 없어요.",
  "scan.leftOut": "제외 {excluded}개 · 따라가지 않은 링크 {links}개",
  "manage.sections": "관리 섹션",
  "manage.overview": "개요",
  "manage.librariesDetail":
    "이 서버가 읽는 폴더와 스캔, 그리고 각각을 볼 수 있는 사람",
  "manage.accountsDetail": "이 서버에 로그인할 수 있는 사람과 그 방법",
  "manage.newAccount": "새 계정",
  "manage.activityDetail":
    "지금 누가 듣고 있는지, 서버가 얼마나 트랜스코딩하는지",
  "overview.detail": "이 보관함에서 처리할 일과 서버의 상태",
  "overview.lastScan": "마지막 스캔: {when}",
  "overview.neverScanned": "스캔한 적 없음",
  "overview.notCompared": "MusicBrainz와 비교하지 않음",
  "maintenance.none": "이 보관함에는 내가 관리할 항목이 없어요.",
  "missing.total": {
    one: "스캔에서 더 이상 찾을 수 없는 파일 {count}개",
    other: "스캔에서 더 이상 찾을 수 없는 파일 {count}개",
  },
  "missing.nothing": "모든 파일이 카탈로그가 알고 있는 위치에 있어요.",
  "missing.notYours":
    "이 보관함의 누락된 파일은 소유자, 매니저, 관리자만 볼 수 있어요.",
  "missing.note":
    "이 곡들은 카탈로그에서 제거하기 전까지 즐겨찾기, 플레이리스트 항목, 재생 기록과 함께 남아 있어요. 그전에 파일이 돌아오면 곡 정보도 그대로 유지돼요. 카탈로그에서 제거한 뒤에도 일정 기간은 복원할 수 있지만, 그 후에는 곡과 그에 연결된 모든 멤버의 데이터가 완전히 사라져요.",
  "missing.since": "{date}부터 누락",
  "missing.cost":
    "플레이리스트 {playlists} · 즐겨찾기 {favorites} · 재생 {plays}",
  "missing.select": "{title} 선택",
  "missing.purgeSelected": "선택한 항목 카탈로그에서 제거 ({count})",
  "missing.purgeAll": "모두 카탈로그에서 제거",
  "missing.confirm": "확인: {count}개 카탈로그에서 제거",
  "missing.purged": {
    one: "{count}곡을 카탈로그에서 제거했어요.",
    other: "{count}곡을 카탈로그에서 제거했어요.",
  },
  "missing.scanning":
    "보관함을 스캔하는 중이에요. 스캔이 끝나면 다시 시도하세요.",
  "missing.failed": "카탈로그에서 제거하지 못했어요. 다시 시도하세요.",
  "missing.more": "더 보기",
  "missing.purgedUntil": {
    one: "{count}곡을 카탈로그에서 제거했어요. {date}까지 복원할 수 있어요.",
    other: "{count}곡을 카탈로그에서 제거했어요. {date}까지 복원할 수 있어요.",
  },
  "missing.purgedTitle": {
    one: "카탈로그에서 제거됨, 아직 복원 가능 ({count})",
    other: "카탈로그에서 제거됨, 아직 복원 가능 ({count})",
  },
  "missing.purgedNote":
    "아직 아무것도 사라지지 않았어요. 복원한 곡은 딸려 있던 모든 데이터와 함께 누락된 파일 목록으로 돌아가요. 파일이 다시 나타나면 곡은 저절로 복원돼요.",
  "missing.deletedAfter": "{date} 이후 완전히 삭제",
  "missing.restore": "복원",
  "missing.restoreOne": "{title} 복원",
  "missing.restoreAll": "모두 복원",
  "missing.restored": {
    one: "{count}곡을 복원했어요.",
    other: "{count}곡을 복원했어요.",
  },
  "missing.restoreFailed": "복원하지 못했어요. 다시 시도하세요.",
  // The update check (RFC-028).
  "update.askTitle": "새 버전을 확인할까요?",
  "update.askBody":
    "이 서버는 하루에 한 번 download.waveflow.app에 최신 버전을 물어보고, 새 버전이 나오면 관리자에게 알려 줄 수 있어요. 요청에는 이 서버의 버전 말고는 아무것도 담기지 않아요. 나중에 관리 › 업데이트에서 바꿀 수 있어요.",
  "update.askYes": "하루에 한 번 확인",
  "update.askNo": "확인하지 않음",
  "update.title": "WaveFlow Server {version}을(를) 사용할 수 있어요",
  "update.current": "이 서버는 {current} 버전으로 실행 중이에요.",
  "update.howTo":
    "Docker라면 새 이미지를 받아 컨테이너를 다시 만드세요. 압축 파일이라면 새 파일을 받아 폴더를 바꾸되, 데이터 폴더는 그대로 두세요.",
  "update.notes": "릴리스 노트와 다운로드",
  "update.later": "나중에",
  "update.dismiss": "이 버전은 다시 표시하지 않기",
  "update.panel": "업데이트",
  "update.enabled":
    "이 서버는 하루에 한 번 download.waveflow.app에서 새 버전을 확인해요.",
  "update.disabled": "이 서버는 새 버전을 확인하지 않아요.",
  "update.policyOn": "WAVEFLOW_UPDATE_CHECK=on으로 켜져 있어요.",
  "update.policyOff": "WAVEFLOW_UPDATE_CHECK=off로 꺼져 있어요.",
  "update.turnOn": "하루에 한 번 확인",
  "update.turnOff": "확인 중지",
  "update.lastChecked": "마지막 확인: {when}.",
  "update.failed": "지난번 확인에서 버전 목록을 읽지 못했어요.",
  "update.upToDate": "{current}이(가) 최신 버전이에요.",
  "update.available": "{version}을(를) 사용할 수 있어요.",
  "update.saveError": "설정을 저장하지 못했어요.",
  "update.never": "아직 확인하지 않았어요.",
};
