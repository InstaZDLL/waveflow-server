// External workers (RFC-033).
import type { TranslationValue } from "..";
import type { workers as en } from "../en/workers";

export const workers: Record<keyof typeof en, TranslationValue> = {
  "workers.panel": "워커",
  "workers.detail":
    "서버 옆에서 실행하는 프로그램으로, 각각 고유한 토큰을 가집니다. 등록하면 인사만 할 수 있습니다. 라이브러리에서 무엇을 할 수 있는지는 해당 라이브러리 소유자가 허용합니다.",
  "workers.off":
    "WAVEFLOW_WORKERS가 꺼져 있습니다. 워커를 등록할 수는 있지만 켜기 전까지는 연결할 수 없습니다.",
  "workers.name": "워커 이름",
  "workers.description": "용도(선택)",
  "workers.register": "등록",
  "workers.nameTaken": "같은 이름의 워커가 이미 있습니다.",
  "workers.error": "워커를 저장할 수 없습니다.",
  "workers.tokenOnce": "{name}의 토큰을 지금 복사하세요. 한 번만 표시됩니다:",
  "workers.none": "등록된 워커가 없습니다.",
  "workers.disabled": "비활성화됨",
  "workers.neverSeen": "연결된 적 없음",
  "workers.lastSeen": "마지막 연결 {when}",
  "workers.noProtocol": "이 서버가 아는 프로토콜을 사용하지 않습니다",
  "workers.notSinceToken": "새 토큰 이후 연결되지 않음",
  "workers.capabilities": "인식됨: {list}",
  "workers.rotate": "새 토큰",
  "workers.delete": "삭제",
  "workers.deleteConfirm": "{name} 영구 삭제",
};
