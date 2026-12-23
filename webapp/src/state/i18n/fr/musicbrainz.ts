// Completing a library's albums from MusicBrainz (RFC-032).
import type { TranslationValue } from "..";
import type { musicbrainz as en } from "../en/musicbrainz";

export const musicbrainz: Record<keyof typeof en, TranslationValue> = {
  "mb.detail":
    "Les genres et les dates d’origine absents de vos fichiers, pris dans la sortie qui correspond à chaque album. Vos fichiers ne sont jamais modifiés, et un tag l’emporte toujours.",
  "mb.givesCredits":
    "Les pistes qu’un rapprochement associe à la sortie reçoivent aussi les crédits que MusicBrainz leur connaît, affichés dans leurs propriétés.",
  "mb.givesCovers":
    "Un album sans pochette reçoit la pochette avant de sa sortie ou, à défaut, celle de son groupe de sorties, prise sur Cover Art Archive, quand il y en a une. Une pochette trouvée dans vos fichiers la remplace toujours.",
  "mb.notYours":
    "Seul un propriétaire ou un gestionnaire de cette bibliothèque décide de ce qui est complété.",
  "mb.enrol": "Comparer cette bibliothèque à MusicBrainz",
  "mb.enrolDetail":
    "Le titre et l’artiste de chaque album sont envoyés à musicbrainz.org, à raison d’une requête par seconde. Rien ne l’est sur vous ni sur vos écoutes.",
  "mb.unavailable":
    "Désactivé sur ce serveur. Un administrateur l’autorise avec WAVEFLOW_MUSICBRAINZ.",
  "mb.fillsNothing":
    "Ce serveur ne remplit ni les genres, ni les dates, ni les pochettes, ni les crédits : accepter un album ne change rien pour l’instant.",
  "mb.autoApply": "Ce serveur applique de lui-même les correspondances sûres.",
  "mb.filters": "Correspondances",
  "mb.state.confident": "Sûrs",
  "mb.state.pending": "À vérifier",
  "mb.state.applied": "Appliqués",
  "mb.state.rejected": "Refusés",
  "mb.state.no_match": "Rien trouvé",
  "mb.reason.noLongerConfident":
    "Il a changé, et correspond moins sûrement à cette sortie.",
  "mb.reason.datedEarlier":
    "Vos fichiers le datent d’avant la parution de ce disque : il s’agit peut-être d’un autre disque du même titre.",
  "mb.status.accepting": {
    one: "{count} album accepté reste à appliquer.",
    other: "{count} albums acceptés restent à appliquer.",
  },
  "mb.status.running": "Comparaison en cours : {done} albums sur {total}.",
  "mb.status.unreachable":
    "MusicBrainz n’a pas répondu. Le reste sera demandé plus tard.",
  "mb.status.asked":
    "C’est demandé. La comparaison commence dès qu’aucune analyse n’est en cours.",
  "mb.status.left": {
    one: "{count} album pas encore comparé.",
    other: "{count} albums pas encore comparés.",
  },
  "mb.status.done": {
    one: "{count} album comparé.",
    other: "{count} albums comparés.",
  },
  "mb.run": "Comparer maintenant",
  "mb.acceptAll": "Tout accepter",
  "mb.confirmAcceptAll": {
    one: "Confirmer : accepter {count} album",
    other: "Confirmer : accepter {count} albums",
  },
  "mb.empty": "Aucun album ici.",
  "mb.more": "Plus d’albums",
  "mb.tracks": { one: "{count} piste", other: "{count} pistes" },
  "mb.paired": {
    one: "{paired} piste associée sur {count}",
    other: "{paired} pistes associées sur {count}",
  },
  "mb.openRelease": "Voir « {title} » sur MusicBrainz",
  "mb.gave": "Complète ce qui manque avec : {facts}",
  "mb.wouldGive": "Serait ajouté là où il manque : {facts}",
  "mb.credits": "crédits des pistes",
  "mb.givesNothing": "Rien à compléter depuis cette sortie",
  "mb.score": "correspondance à {score}",
  "mb.namedByFiles": "nommée par vos fichiers",
  "mb.nothingFound": "Rien trouvé sur MusicBrainz",
  "mb.outdated": "L’album a changé depuis sa comparaison.",
  "mb.accepting": "Accepté, en attente de son tour",
  "mb.accept": "Accepter",
  "mb.reject": "Refuser",
  "mb.undo": "Annuler",
  "mb.retry": "Chercher à nouveau",
  "mb.failed": "L’opération a échoué. Réessayez.",
  "mb.off": "MusicBrainz est désactivé pour ce serveur ou cette bibliothèque.",
  "mb.unfit":
    "MusicBrainz n’a plus cette sortie, ou aucune de ses pistes n’est dans cet album. Cherchez à nouveau pour en trouver une autre.",
  "mb.unreachable": "MusicBrainz n’a pas répondu. Réessayez dans un instant.",
  "mb.moved":
    "Cet album avait changé entre-temps. Le voici tel qu’il est maintenant.",
  "mb.kinds": "Ce qui est comparé",
  "mb.kind.albums": "Albums",
  "mb.kind.artists": "Artistes",
  "mb.state.accepted": "Acceptés",
  "mb.artists.detail":
    "Un artiste n’est jamais accepté tout seul : deux groupes peuvent porter le même nom. Lisez ce qui distingue celui-ci de ses homonymes avant de l’accepter.",
  "mb.artists.empty": "Aucun artiste ici.",
  "mb.artists.more": "Plus d’artistes",
  "mb.artists.evidence": {
    one: "{count} album associé crédite cet artiste",
    other: "{count} albums associés créditent cet artiste",
  },
  "mb.artists.byName": "trouvé par son nom seul",
  "mb.artists.open": "Voir « {name} » sur MusicBrainz",
  "mb.artists.acceptCredited": "Accepter ceux dont vos albums répondent",
  "mb.artists.confirmAcceptCredited": {
    one: "Confirmer : accepter {count} artiste",
    other: "Confirmer : accepter {count} artistes",
  },
  "mb.artists.unfit":
    "MusicBrainz n’a plus cet artiste. Cherchez à nouveau pour en trouver un autre.",
  "mb.artists.moved":
    "Cet artiste avait changé entre-temps. Le voici tel qu’il est maintenant. Si ses fichiers ont changé, cherchez-le à nouveau.",
  "mb.artists.batchMoved":
    "Les artistes dont vos albums répondent ont changé entre-temps. Vérifiez le nombre, puis confirmez à nouveau.",
};
