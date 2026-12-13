// A library's requests and the workers that fetch them (RFC-033).
import type { TranslationValue } from "..";
import type { jobs as en } from "../en/jobs";

export const jobs: Record<keyof typeof en, TranslationValue> = {
  "jobs.detail":
    "구성원이 이 라이브러리에 요청한 항목과 이를 가져오는 워커입니다.",
  "jobs.notYours":
    "이 라이브러리의 요청은 소유자와 관리자만 결정할 수 있습니다.",
  "jobs.kind.release": "앨범 및 기타 발매작",
  "jobs.policy.title": "음반 요청",
  "jobs.policy.detail":
    "이 라이브러리의 구성원이 여기에 없는 음악을 요청할 수 있는지, 각 요청이 승인을 기다리는지 정합니다.",
  "jobs.policy.off": "끔: 아무도 요청할 수 없음",
  "jobs.policy.manual": "각 요청이 승인을 기다림",
  "jobs.policy.auto": "요청이 에디션을 지정하면 즉시 대기열에 추가",
  "jobs.policy.error": "선택 사항을 저장하지 못했습니다.",
  "jobs.grants.title": "이 라이브러리의 워커",
  "jobs.grants.detail":
    "워커는 자신이 선언한 기능 중 사용자가 허용한 것만 여기서 수행합니다. 선택하기 전에는 아무것도 허용되지 않습니다.",
  "jobs.grants.error": "허용 설정을 저장하지 못했습니다.",
  "jobs.grants.none":
    "이 서버에 등록된 워커가 없습니다. 워커는 관리자가 등록합니다.",
  "jobs.grants.disabled": "관리자가 사용 중지함",
  "jobs.grants.of": "{name}이(가) 이 라이브러리에서 할 수 있는 일",
  "jobs.grants.notInForce": "현재 적용되지 않음",
  "jobs.grants.declaresNothing": "허용할 수 있는 기능을 선언하지 않았습니다.",
  "jobs.capability.acquireRelease": "앨범 및 기타 발매작 가져오기",
  "jobs.capability.acquireRecording": "개별 녹음 가져오기",
  "jobs.capability.acquireClip": "뮤직비디오 가져오기",
  "jobs.capability.catalogRead": "이 라이브러리의 카탈로그 읽기",
  "jobs.capability.audioRead": "이 라이브러리의 오디오 읽기",
  "jobs.capability.deliver": "이 라이브러리에 파일 전달",
  "jobs.capability.requestCreate": "자체 요청 제안",
  "jobs.state.pending": "결정 필요",
  "jobs.state.queued": "대기 중",
  "jobs.state.claimed": "가져오는 중",
  "jobs.state.delivering": "전달 중",
  "jobs.state.publishing": "게시 중",
  "jobs.state.blocked": "중단됨",
  "jobs.state.succeeded": "완료",
  "jobs.state.notFound": "찾을 수 없음",
  "jobs.state.failed": "실패",
  "jobs.state.refused": "거절됨",
  "jobs.state.cancelled": "취소됨",
  "jobs.state.expired": "포기됨",
  "jobs.state.merged": "병합됨",
  "jobs.phase.searching": "검색 중",
  "jobs.phase.downloading": "다운로드 중",
  "jobs.phase.converting": "변환 중",
  "jobs.phase.delivering": "전달 중",
  "jobs.blocked.finalPathTaken":
    "파일 중 하나가 사용할 이름을 다른 파일이 이미 쓰고 있습니다.",
  "jobs.blocked.fileMissing": "파일 중 하나가 더 이상 없습니다.",
  "jobs.blocked.unreadable": "파일 중 하나를 음악으로 읽을 수 없습니다.",
  "jobs.blocked.fileChanged": "파일 중 하나가 전달된 것과 다릅니다.",
  "jobs.blocked.diskError": "디스크가 파일 중 하나를 거부했습니다.",
  "jobs.blocked.serverError": "서버가 트랙을 기록하는 중 실패했습니다.",
  "jobs.error.unavailable": "워커가 찾지 못했습니다.",
  "jobs.error.qualityUnavailable": "워커가 허용하는 음질로는 구할 수 없습니다.",
  "jobs.error.rejectedContent": "워커가 찾은 것은 이 음반이 아니었습니다.",
  "jobs.error.timedOut": "워커의 시간이 초과되었습니다.",
  "jobs.error.internal": "워커가 실패했습니다.",
  "jobs.error.publicationAbandoned": "게시가 포기되었습니다.",
  "jobs.error.editionUnknown":
    "요청된 에디션을 MusicBrainz에서 찾을 수 없습니다.",
  "jobs.error.editionNotInGroup": "요청된 에디션은 다른 음반의 것입니다.",
  "jobs.someone": "이전 구성원",
  "jobs.untitled": "제목 없는 요청",
  "jobs.askedBy": "요청자: {names}",
  "jobs.nobodyLeft": "더 이상 요청하는 사람이 없습니다",
  "jobs.editionNamed": "요청이 에디션을 지정했습니다.",
  "jobs.heldBy": "담당: {name}",
  "jobs.attempt": "{count}번째 시도",
  "jobs.progress": "{title} 진행 상황",
  "jobs.delivered": {
    one: "{count}곡 중 {delivered}곡 전달됨",
    other: "{count}곡 중 {delivered}곡 전달됨",
  },
  "jobs.missing": { one: "{count}곡 누락", other: "{count}곡 누락" },
  "jobs.approve": "승인",
  "jobs.refuse": "거절",
  "jobs.cancel": "중지",
  "jobs.retry": "다시 시도",
  "jobs.abandon": "포기",
  "jobs.confirm": "확인하려면 다시 클릭",
  "jobs.toDecide": "결정 필요",
  "jobs.running": "진행 중",
  "jobs.done": "종료됨",
  "jobs.none": "아직 이 라이브러리에 요청된 것이 없습니다.",
  "jobs.incomplete":
    "일부 요청을 읽지 못했습니다. 아래 목록에 결정이 필요한 요청이나 중단된 게시가 빠져 있을 수 있습니다.",
  "jobs.cut":
    "아래 목록에 이전 요청이 빠져 있을 수 있습니다. 목록 아래의 ‘이전 요청’에서 볼 수 있습니다.",
  "jobs.older": "이전 요청",
  "jobs.olderFailed": "이전 요청을 읽지 못했습니다.",
  "jobs.actionFailed": "수행하지 못했습니다.",
  "jobs.catalogueDown":
    "지금은 MusicBrainz에 문의할 수 없습니다. 잠시 후 다시 시도하세요.",
  "jobs.changed": "이 요청은 이미 상태가 바뀌었습니다.",
  "jobs.abandonRunning":
    "파일을 아직 회수하는 중입니다. 끝나면 목록에 표시됩니다.",
  "jobs.abandonAgain": "이번에는 끝까지 포기하지 못했습니다. 다시 포기하세요.",
  "jobs.namedEditionRefused":
    "이 요청이 지정한 에디션은 가져올 수 없습니다. MusicBrainz에 없거나 다른 음반의 것입니다. 이 요청은 거절할 수밖에 없습니다.",
  "jobs.edition.title": "{title}의 에디션",
  "jobs.edition.close": "닫기",
  "jobs.edition.detail":
    "음반에는 여러 에디션이 있으며 각각 수록곡이 다릅니다. 워커는 선택한 에디션만 가져옵니다.",
  "jobs.edition.none":
    "MusicBrainz에 이 제목으로 된 이 음반의 에디션이 없습니다. 아래에 붙여 넣으세요.",
  "jobs.edition.paste":
    "목록에 없나요? MusicBrainz 릴리스의 주소나 식별자를 붙여 넣으세요",
  "jobs.edition.pasteUnread": "MusicBrainz 릴리스가 아닙니다.",
  "jobs.edition.otherRecord":
    "이 에디션은 요청된 음반이 아닌 다른 음반의 것입니다.",
  "jobs.edition.unknown": "MusicBrainz에 해당 릴리스가 없습니다.",
  "jobs.edition.refused": "이 에디션은 등록된 그대로는 가져올 수 없습니다.",
  "jobs.edition.conflict":
    "이 에디션을 승인하지 못했습니다. 그동안 요청이 바뀌었거나 다른 요청이 이미 이 에디션을 지정하고 있습니다.",
  "jobs.edition.approve": "이 에디션으로 승인",
};
