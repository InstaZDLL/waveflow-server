// Links to the identity provider: Settings, the return page, the invitation
// and the administration panel (RFC-031 decision 5).
import type { TranslationValue } from "..";
import type { identity as en } from "../en/identity";

export const identity: Record<keyof typeof en, TranslationValue> = {
  "identity.title": "ID 공급자",
  "identity.detail":
    "{provider} 계정으로 이 서버에 로그인합니다. 연결되는 것은 그곳에서의 신원이며, 이름이나 이메일 주소가 아닙니다.",
  "identity.none":
    "연결되지 않았습니다. 연결하면 비밀번호와 함께 {provider}(으)로도 로그인할 수 있습니다.",
  "identity.link": "{provider}에 연결",
  "identity.linked": "{when}에 연결됨",
  "identity.lastSignIn": "이를 통한 마지막 로그인 {when}",
  "identity.unlink": "연결 해제",
  "identity.unlinkDetail":
    "연결을 해제하려면 비밀번호를 입력하세요. 해제하면 비밀번호로만 로그인합니다.",
  "identity.unlinkAskAdmin":
    "이 계정은 공급자가 만들었기 때문에 연결 해제를 확인할 비밀번호가 없습니다. 관리자에게 해제를 요청하세요.",
  "identity.password": "비밀번호",
  "identity.confirmUnlink": "{provider} 연결 해제",
  "identity.linkError":
    "{provider}에 연결할 수 없습니다. 나중에 다시 시도하세요.",
  "identity.linkElsewhere":
    "{provider} 연결은 Home Assistant 안이 아니라 서버 주소에서 해요.",
  "identity.unlinkError": "연결을 해제하지 못했습니다. 다시 시도하세요.",
  "identity.signInAgain":
    "먼저 다시 로그인하세요. 토큰이 승인한 세션이 아니라 직접 연 세션이 필요합니다.",
  "identity.alreadyLinked": "이 계정은 이미 연결되어 있습니다.",
  "identity.wrongPassword":
    "이 계정의 비밀번호가 아닙니다. 공급자가 만든 계정에는 관리자가 설정하기 전까지 비밀번호가 없습니다.",
  "identity.linking": "계정을 연결하는 중…",
  "identity.linkConflict":
    "이 신원은 이미 이 서버의 계정에 연결되어 있거나, 계정에 이미 연결이 있습니다.",
  "identity.backToSettings": "설정으로 돌아가기",
  "identity.invitationOpening": "초대를 여는 중…",
  "identity.invitationLeft":
    "공급자 페이지에서 돌아왔습니다. 초대를 다시 열려면 그 주소를 한 번 더 여세요.",
  "identity.invitationInvalid":
    "이 초대는 더 이상 쓸 수 없습니다. 이미 사용되었거나, 새 초대로 대체되었거나, 만료되었습니다. 관리자에게 새 초대를 요청하세요.",
  "identity.adminTitle": "ID 공급자",
  "identity.adminLinked": "{subject}(으)로 연결됨",
  "identity.adminNone": "연결되지 않음",
  "identity.subject": "주체 (sub)",
  "identity.subjectHint":
    "이 서버가 그 사람에 대해 받는 sub이며, 공급자 화면에 표시되는 식별자와 항상 같지는 않습니다. 확실하지 않으면 초대를 보내세요.",
  "identity.linkSubject": "연결",
  "identity.invite": "연결 초대",
  "identity.inviteOnce":
    "이 주소를 계정 소유자에게 보내세요. 한 번만 표시되고, 하나의 신원만 연결하며, {when}에 만료됩니다:",
  "identity.adminUnlink": "연결 해제",
  "identity.adminUnlinkConfirm": "{username} 연결 해제",
  "identity.adminUnlinkWarning":
    "연결을 해제하면 이 계정은 비밀번호로만 로그인합니다.",
  "identity.createdByProvider":
    "공급자가 이 계정을 만들었습니다. 아무도 비밀번호를 모를 수 있으며, 연결을 해제하면 로그인할 방법이 없을 수 있습니다. 해제한 뒤 초대를 보내거나 먼저 비밀번호를 설정하세요.",
  "identity.roleManaged": "역할은 공급자의 관리자 그룹을 따릅니다.",
  "identity.conflict":
    "그 신원은 이미 다른 계정의 것이거나, 이 계정이 이미 연결되어 있습니다.",
  "identity.invalidSubject": "주체는 1~255자이며 줄바꿈을 포함할 수 없습니다.",
  "identity.adminError": "완료하지 못했습니다. 다시 시도하세요.",
};
