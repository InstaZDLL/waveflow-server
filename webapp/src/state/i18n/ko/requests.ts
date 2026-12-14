// What a member asks a library for (RFC-033).
import type { TranslationValue } from "..";
import type { requests as en } from "../en/requests";

export const requests: Record<keyof typeof en, TranslationValue> = {
  "requests.title": "내 요청",
  "requests.detail": "이 서버에 요청한 앨범과 각 요청의 진행 상황이에요.",
  "requests.section": "보관함에 없나요?",
  "requests.sectionDetail":
    "제목으로, 범위를 좁히려면 아티스트도 함께 MusicBrainz에서 앨범을 찾아 보관함에 없는 앨범을 요청해 보세요.",
  "requests.look": "MusicBrainz에서 찾기",
  "requests.recordTitle": "앨범 제목",
  "requests.recordArtist": "아티스트(선택)",
  "requests.setAside": {
    one: "{count}개는 보관함에 이미 있는 것으로 보여 표시하지 않았어요.",
    other: "{count}개는 보관함에 이미 있는 것으로 보여 표시하지 않았어요.",
  },
  "requests.showAll": "그래도 표시",
  "requests.libraryUnread":
    "보관함에 이미 있는 항목을 확인하지 못해 아무것도 제외하지 않았어요. 다시 찾으면 확인해요.",
  "requests.looking": "MusicBrainz에 문의하는 중…",
  "requests.lookFailed":
    "지금은 MusicBrainz에 문의할 수 없어요. 잠시 후 다시 시도해 주세요.",
  "requests.nothingElse":
    "이 검색에 대해 보관함에 없는 항목이 MusicBrainz에 없어요.",
  "requests.offline":
    "지금 온라인인 워커가 없어요. 요청은 워커가 돌아올 때까지 대기해요.",
  "requests.ask": "요청",
  "requests.dialogTitle": "{title} 요청",
  "requests.note": "결정하는 사람에게 남기는 메모",
  "requests.noteHint": "선택 사항. 원하는 에디션 등.",
  "requests.send": "요청 보내기",
  "requests.mine": "내 요청 보기",
  "requests.error.off": "이 보관함은 더 이상 요청을 받지 않아요.",
  "requests.error.already": "이미 이 앨범을 요청했어요.",
  "requests.error.limit":
    "이 보관함에서 진행 중인 요청이 허용된 수에 도달했어요. 일부가 끝나기를 기다리거나 하나를 철회해 주세요.",
  "requests.error.failed": "요청을 보낼 수 없어요.",
  "requests.error.unanswered":
    "서버가 제때 응답하지 않았고, 요청이 접수되었을 수도 있어요. 다시 보내기 전에 내 요청을 확인해 주세요.",
  "requests.state.pending": "승인 대기 중",
  "requests.state.queued": "승인됨, 워커 대기 중",
  "requests.state.claimed": "가져오는 중",
  "requests.state.delivering": "전달 중",
  "requests.state.publishing": "보관함에 추가하는 중",
  "requests.state.succeeded": "보관함에 추가됨",
  "requests.state.notFound": "찾을 수 없음",
  "requests.state.failed": "실패",
  "requests.state.refused": "거절됨",
  "requests.state.cancelled": "취소됨",
  "requests.state.expired": "포기함",
  "requests.state.merged": "다른 요청에 합쳐짐",
  "requests.state.withdrawn": "철회됨",
  "requests.none": "아직 요청한 것이 없어요.",
  "requests.search": "앨범 검색",
  "requests.withdraw": "철회",
  "requests.withdrawFailed": "요청을 철회할 수 없어요.",
  "requests.inLibrary": "{library}에서",
  "requests.yourNote": "메모: {note}",
};
