/**
 * Dictionnaire français.
 * Map plate clé → message ; les espaces réservés {name} sont interpolés à l'exécution.
 * Doit contenir exactement les mêmes clés que en.ts.
 */
export const fr: Record<string, string> = {
  // Libellés communs partagés par plusieurs vues.
  'common.confirm': 'Confirmer',
  'common.cancel': 'Annuler',
  'common.close': 'Fermer',
  'common.retry': 'Réessayer',
  'common.loading': 'Chargement',
  'common.error': 'Erreur',
  'common.browse': 'Parcourir…',
  'common.refresh': 'Actualiser',
  'common.configure': 'Configurer',
  'common.openSettings': 'Ouvrir les paramètres',
  'common.openPerks': 'Ouvrir atrocity.gg/perks',
  'common.version': 'Version',
  'common.size': 'Taille',
  'common.path': 'Chemin',
  'common.file': 'Fichier',
  'common.archive': 'Archive',
  'common.backup': 'Sauvegarde',
  'common.game': 'Jeu',
  'common.actions': 'Actions',
  'common.unknown': 'Inconnu',
  'common.notConfigured': 'Non configuré',
  'common.readError': 'Lecture impossible',
  'common.updates': 'Mises à jour',

  // Coquille de l'application (App.tsx).
  'app.previewBannerTitle': 'Mode aperçu web',
  'app.previewBannerBody':
    'interface de développement : les commandes Tauri sont simulées et les installations/restaurations sont désactivées. Utilisez l’application de bureau pour toute action réelle.',
  'app.downloadWatchUnavailable': 'Surveillance Downloads indisponible',
  'app.settingsUnavailable': 'Paramètres inaccessibles',
  'app.dismissDownloadError': 'Impossible d’ignorer ce téléchargement : {error}',
  'app.useDownloadError': 'Impossible d’utiliser ce téléchargement : {error}',
  'app.closeDialogTitle': 'Fermer AuiUpdater',
  'app.closeDialogBody':
    'Réduisez la fenêtre dans la zone de notification pour garder AuiUpdater actif en arrière-plan, ou quittez complètement l’application.',
  'app.closeDialogMinimize': 'Réduire dans la zone de notification',
  'app.closeDialogQuit': 'Tout fermer',
  'app.interruptedTitle': 'Opération précédente interrompue',
  'app.interruptedBody':
    'AuiUpdater a été fermé pendant une installation ou une restauration précédente. Des dossiers temporaires résiduels ont été détectés : {paths}. Ne les supprimez pas pour le moment : vérifiez d’abord la vue Sauvegardes et vos dossiers de jeu. Consultez la vue Journaux pour plus de détails.',

  // Repli en cas de plantage (components/ErrorBoundary.tsx).
  'errorBoundary.title': 'L’interface a planté',
  'errorBoundary.body':
    'Une erreur inattendue est survenue lors de l’affichage de l’interface. Vos dossiers de jeu et vos sauvegardes n’ont pas été touchés. Rechargez l’interface, et consultez la vue Journaux si le problème persiste.',
  'errorBoundary.reload': 'Recharger l’interface',

  // Barre latérale.
  'sidebar.tagline': 'Votre compagnon atrocityUI',
  'sidebar.navLabel': 'Navigation principale',
  'sidebar.dashboard': 'Dashboard',
  'sidebar.retail': 'Retail',
  'sidebar.forever': 'Forever',
  'sidebar.backups': 'Sauvegardes',
  'sidebar.settings': 'Paramètres',
  'sidebar.logs': 'Journaux',

  // Notifications toast.
  'toast.closeLabel': 'Fermer la notification',

  // Composants d'interface partagés (components/ui.tsx).
  'ui.dismissErrorLabel': 'Masquer l’erreur',

  // Invite de téléchargement (components/DownloadPrompt.tsx).
  'download.title': 'Nouveau ZIP détecté',
  'download.stableHint':
    'Le fichier est stable depuis deux analyses. Choisis le jeu correspondant au pack que tu as téléchargé.',
  'download.noInstallStrong': 'Aucun fichier n’est installé à cette étape.',
  'download.noInstallBody':
    'Le ZIP sera inspecté dans la vue du jeu, puis tu confirmeras toi-même l’installation.',
  'download.useForRetail': 'Utiliser pour Retail',
  'download.useForForever': 'Utiliser pour Forever',
  'download.dismiss': 'Ignorer',
  'download.detectedAt': 'Détecté le',

  // Vue tableau de bord.
  'dashboard.subtitle': 'Vue d’ensemble de vos installations World of Warcraft.',
  'dashboard.wowRunningHint': 'Fermez World of Warcraft avant toute installation ou restauration.',
  'dashboard.wowRunning': 'WoW en cours d’exécution',
  'dashboard.wowClosed': 'WoW fermé',
  'dashboard.wowUnknown': 'État de WoW inconnu',
  'dashboard.detectError': 'Détection impossible',
  'dashboard.statusAnalyzing': 'Analyse…',
  'dashboard.statusFolderNotFound': 'Dossier introuvable',
  'dashboard.statusInvalidInstall': 'Installation invalide',
  'dashboard.statusOperational': 'Opérationnelle',
  'dashboard.packRetail': 'Pack pour le dossier _retail_',
  'dashboard.packForever': 'Pack pour le dossier _forever_',
  'dashboard.installedVersion': 'Version installée',
  'dashboard.state': 'État',
  'dashboard.loadingSettings': 'Chargement des paramètres…',
  'dashboard.noDetectionData': 'Aucune donnée de détection.',
  'dashboard.manageInstall': 'Gérer l’installation',
  'dashboard.officialChangelog': 'Changelog officiel : ',
  'dashboard.configuredManifest': 'Manifeste configuré : ',
  'dashboard.checkUpdates': 'Vérifier les mises à jour',
  'dashboard.checkError': 'Vérification impossible',
  'dashboard.checkedOn': '— vérifié le {date}',
  'dashboard.noReleases': 'Aucune version publiée dans cette source.',
  'dashboard.publishedOn': 'Publiée le {date}',
  'dashboard.sha256': 'sha256 : {hash}',
  'dashboard.viewChanges': 'Voir les changements {flavor}',
  'dashboard.copyLink': 'Copier le lien',
  'dashboard.updatesDisabled':
    'Vérification des versions désactivée. Réactivez le changelog officiel ou ajoutez un manifeste dans les paramètres.',
  'dashboard.assistedDownload': 'Téléchargement assisté',
  'dashboard.helpTitle': 'Aide',
  'dashboard.assistedDownloadBody':
    'Ouvre Perks dans ton navigateur habituel, où ta session est déjà connectée. Clique une fois sur Download : AuiUpdater détectera le ZIP stable, sans lire tes cookies ni piloter le navigateur.',
  'dashboard.watchedFolder': 'Dossier surveillé : {path}',
  'dashboard.watchDisabled': 'Surveillance Downloads désactivée ou dossier non configuré.',
  'dashboard.updateAvailableFor': 'Mise à jour disponible : {flavors}.',
  'dashboard.noUpdateHint':
    'Aucune version plus récente détectée : lancez une vérification pour activer le téléchargement assisté.',
  'dashboard.howItWorks': 'Comment ça marche',
  'dashboard.step1a': 'Téléchargez l’archive ZIP d’',
  'dashboard.step1b': 'depuis votre compte sur',
  'dashboard.step1c': ', en choisissant le pack Retail ou Forever correspondant.',
  'dashboard.step2a': 'Dans la vue',
  'dashboard.step2b': 'ou',
  'dashboard.step2c':
    ', choisissez le dossier du jeu et le ZIP détecté (ou sélectionnez-le manuellement), vérifiez l’inspection puis confirmez l’installation : une sauvegarde est créée au préalable.',
  'dashboard.step3a': 'Lancez World of Warcraft et tapez',
  'dashboard.step3b': 'dans le chat pour finaliser la configuration de l’addon.',
  'dashboard.perksOpenedToast':
    'Perks est ouvert dans ton navigateur. Clique une fois sur Download ; AuiUpdater surveille ensuite le dossier configuré.',
  'dashboard.copiedToast': 'Copié dans le presse-papiers.',
  'dashboard.copyFailedToast': 'Copie impossible dans cet environnement.',

  // Mise à jour de l’application (components/AppUpdateFooter.tsx).
  'appUpdate.versionLabel': 'Version {version}',
  'appUpdate.check': 'Rechercher une mise à jour de l’application',
  'appUpdate.upToDate': 'AuiUpdater est à jour.',
  'appUpdate.available': 'La version {version} est disponible.',
  'appUpdate.publishedOn': 'Publiée le {date}',
  'appUpdate.notes': 'Notes de version',
  'appUpdate.confirmTitle': 'Installer AuiUpdater {version} ?',
  'appUpdate.confirmBody':
    'La mise à jour sera téléchargée depuis la release GitHub officielle et sa signature sera vérifiée avant tout remplacement. AuiUpdater se fermera et redémarrera automatiquement ; vos paramètres et sauvegardes sont conservés.',
  'appUpdate.confirmLabel': 'Télécharger et installer',
  'appUpdate.downloading': 'Téléchargement de la mise à jour… {percent}',
  'appUpdate.downloadingUnknown': 'Téléchargement de la mise à jour…',
  'appUpdate.installError': 'La mise à jour n’a pas pu être installée',
  'appUpdate.installStarted': 'Installation de la version {version}… AuiUpdater va redémarrer.',
  'appUpdate.previewNotice':
    'Mode aperçu web : les mises à jour de l’application sont désactivées.',

  // Vue de jeu (installation / mise à jour d'une version).
  'game.subtitle': 'Installer ou mettre à jour atrocityUI pour World of Warcraft {flavor}.',
  'game.officialSourceTitle': 'Source officielle uniquement.',
  'game.officialSourceBody':
    'Téléchargez l’archive ZIP d’atrocityUI depuis votre compte sur atrocity.gg/perks, en choisissant le pack {flavor}. Évitez les sites tiers et les liens inconnus.',
  'game.finalizeTitle': 'Finalisation dans le jeu.',
  'game.finalizeBodyA': 'Après l’installation, lancez World of Warcraft et tapez',
  'game.finalizeBodyB': 'dans le chat pour terminer la configuration de l’addon.',
  'game.step1Title': 'Dossier du jeu',
  'game.folderLabel': 'Dossier d’installation de WoW ({flavor})',
  'game.folderHint':
    'Sélectionne le dossier {folder} contenant Interface (ex. C:\\Program Files (x86)\\World of Warcraft\\{folder}).',
  'game.browseFolderTitle': 'Choisir le dossier de WoW ({flavor})',
  'game.validateFolder': 'Valider le dossier',
  'game.savePath': 'Enregistrer ce chemin',
  'game.validationError': 'Validation impossible',
  'game.folderValid': 'Dossier valide',
  'game.folderInvalid': 'Dossier invalide',
  'game.versionBadge': 'Version {version}',
  'game.step2Title': 'Archive ZIP de l’addon',
  'game.archiveLabel': 'Archive ZIP téléchargée',
  'game.archiveHint': 'Sélectionnez le fichier .zip téléchargé depuis votre compte officiel.',
  'game.inspectArchive': 'Inspecter l’archive',
  'game.inspectionError': 'Inspection impossible',
  'game.filesCount': '({count} fichiers)',
  'game.detectedVersion': 'Version détectée',
  'game.interfaceFolder': 'Dossier Interface',
  'game.present': 'présent',
  'game.absent': 'absent',
  'game.fonts': 'Polices',
  'game.fontsPresent': 'présentes',
  'game.fontsAbsent': 'absentes',
  'game.step3Title': 'Installation',
  'game.versionOptional': 'Version (facultatif)',
  'game.versionHint': 'Laissez vide pour conserver la version détectée dans l’archive.',
  'game.gameFolder': 'Dossier du jeu',
  'game.backupCreatedIn': 'Sauvegarde créée dans',
  'game.notConfiguredDash': '— non configuré —',
  'game.wowRunningWarningA': 'World of Warcraft semble être',
  'game.wowRunningStrong': 'en cours d’exécution',
  'game.wowRunningWarningB': '. Fermez-le complètement avant de lancer l’installation.',
  'game.missingPrefix': 'Pour installer, il manque : {items}.',
  'game.missingGameFolder': 'le dossier du jeu',
  'game.missingZipArchive': 'l’archive ZIP',
  'game.missingBackupFolder': 'le dossier de sauvegardes (Paramètres)',
  'game.missingValidatedFolder': 'un dossier de jeu validé',
  'game.missingValidArchive': 'une archive ZIP inspectée et valide',
  'game.missingWowClosed': 'WoW fermé',
  'game.installArchive': 'Installer l’archive',
  'game.installError': 'Échec de l’installation',
  'game.installDone': 'Installation terminée',
  'game.finalizeHintA': 'Lancez World of Warcraft et tapez',
  'game.finalizeHintB': 'dans le chat pour finaliser.',
  'game.savePathSuccessPreview': 'Aperçu web : chemin appliqué à l’interface (non persisté).',
  'game.savePathSuccess': 'Chemin enregistré dans les paramètres.',
  'game.savePathError': 'Enregistrement impossible : {error}',
  'game.installSuccessFallback': 'Installation terminée.',
  'game.perksOpenedToast':
    'Page Perks ouverte dans ton navigateur. Choisis le pack Retail ou Forever, puis clique une fois sur Download.',
  'game.confirmTitle': 'Installer l’archive sur {flavor} ?',
  'game.confirmLabel': 'Installer',
  'game.confirmBodyA': 'Vous allez installer le pack',
  'game.confirmBodyB': 'pour',
  'game.confirmBodyStrong': 'World of Warcraft {flavor}',
  'game.priorBackup': 'Sauvegarde préalable',
  'game.versionDetectedInArchive': 'détectée dans l’archive',
  'game.confirmWarning':
    'Une sauvegarde de l’installation actuelle sera créée avant l’installation.',
  'game.confirmWarningWowOpen':
    'WoW est actuellement détecté comme ouvert : fermez-le avant de continuer.',
  'game.confirmWarningWowClosed': 'Assurez-vous que World of Warcraft est fermé.',

  // Vue sauvegardes.
  'backups.title': 'Sauvegardes',
  'backups.subtitle': 'Sauvegardes créées avant chaque installation, avec restauration en un clic.',
  'backups.noRootTitle': 'Aucun dossier de sauvegardes configuré',
  'backups.noRootBody':
    'Définissez le dossier racine des sauvegardes dans les paramètres pour lister et restaurer vos sauvegardes.',
  'backups.folderTitle': 'Dossier de sauvegardes',
  'backups.retention': 'Rétention configurée : {count} sauvegarde(s) conservée(s) par jeu.',
  'backups.restoreError': 'Échec de la restauration',
  'backups.emptyTitle': 'Aucune sauvegarde',
  'backups.emptyBody': 'Les sauvegardes créées lors des installations apparaîtront ici.',
  'backups.colId': 'Identifiant',
  'backups.colCreatedAt': 'Créée le',
  'backups.colOriginFolder': 'Dossier d’origine',
  'backups.restore': 'Restaurer',
  'backups.restoreSuccessFallback': 'Restauration terminée.',
  'backups.confirmTitle': 'Restaurer cette sauvegarde ?',
  'backups.confirmBodyA': 'La sauvegarde',
  'backups.confirmBodyB': '({flavor}, créée le {date}) va être restaurée.',
  'backups.targetFolder': 'Dossier cible',
  'backups.confirmWarningA': 'Les dossiers',
  'backups.confirmWarningB': ',',
  'backups.confirmWarningC': 'et',
  'backups.confirmWarningD':
    'actuels seront remplacés par le contenu de la sauvegarde. Fermez World of Warcraft avant de continuer. Une sauvegarde de sécurité de l’état actuel sera créée avant la restauration.',

  // Vue journaux.
  'logs.title': 'Journaux',
  'logs.subtitle': 'Événements et erreurs remontés par le backend Tauri.',
  'logs.filterPlaceholder': 'Filtrer par message ou niveau…',
  'logs.emptyFilterTitle': 'Aucun résultat',
  'logs.emptyTitle': 'Aucune entrée de journal',
  'logs.emptyFilterBody': 'Aucune entrée ne correspond au filtre.',
  'logs.emptyBody': 'Les événements apparaîtront ici après actualisation.',
  'logs.fileLocation': 'Fichier journal persistant : {path}',

  // Vue paramètres.
  'settings.title': 'Paramètres',
  'settings.subtitle': 'Configuration de l’application.',
  'settings.unsavedChanges': 'Modifications non enregistrées',
  'settings.reset': 'Réinitialiser',
  'settings.save': 'Enregistrer',
  'settings.loadError': 'Chargement impossible',
  'settings.saveError': 'Enregistrement impossible',
  'settings.folders': 'Dossiers',
  'settings.retailFolderLabel': 'Dossier du jeu — Retail',
  'settings.retailFolderHint': 'Dossier d’installation de World of Warcraft (version Retail).',
  'settings.foreverFolderLabel': 'Dossier du jeu — Forever',
  'settings.foreverFolderHint': 'Dossier d’installation de World of Warcraft (version Forever).',
  'settings.backupRootLabel': 'Dossier racine des sauvegardes',
  'settings.backupRootHint': 'Les sauvegardes créées avant chaque installation y sont stockées.',
  'settings.downloadsLabel': 'Dossier Downloads surveillé',
  'settings.downloadsHint':
    'Les nouveaux ZIP stables dont le nom commence par « atrocityUI » (nom de fichier par défaut du pack) y sont détectés automatiquement. Laisse vide pour désactiver. Aucun cookie ou identifiant navigateur n’est lu.',
  'settings.browseRetailTitle': 'Choisir le dossier Retail',
  'settings.browseForeverTitle': 'Choisir le dossier Forever',
  'settings.browseBackupTitle': 'Choisir le dossier de sauvegardes',
  'settings.browseDownloadsTitle': 'Choisir le dossier Downloads',
  'settings.sourceLabel': 'Source des versions',
  'settings.sourceHint':
    'Changelog officiel par défaut. Tu peux utiliser un manifeste JSON HTTPS personnalisé ; laisse vide pour désactiver les contrôles.',
  'settings.intervalLabel': 'Intervalle de vérification (minutes)',
  'settings.intervalHint': '0 désactive la vérification automatique.',
  'settings.preferences': 'Préférences',
  'settings.languageLabel': 'Langue',
  'settings.languageHint':
    'Appliquée immédiatement et mémorisée. « Auto » suit la langue d’affichage de Windows.',
  'settings.languageAuto': 'Auto (langue du système)',
  'settings.notificationsLabel': 'Notifications',
  'settings.notificationsDesc':
    'Afficher une notification lorsqu’une nouvelle version est disponible.',
  'settings.launchOnStartupLabel': 'Lancer au démarrage',
  'settings.launchOnStartupDesc': 'Ouvrir AuiUpdater automatiquement au démarrage de Windows.',
  'settings.retentionLabel': 'Rétention des sauvegardes',
  'settings.retentionHint': 'Nombre de sauvegardes conservées par jeu lors des installations.',
  'settings.about': 'À propos',
  'settings.aboutLine': '— interface de bureau Tauri (React + TypeScript + Vite).',
  'settings.aboutPrivacy':
    'Aucun identifiant, jeton ou secret n’est saisi ni stocké par cette application. Les chemins et préférences sont enregistrés localement via le backend Tauri.',
  'settings.previewNotice': 'Mode aperçu web actif : les paramètres ne sont pas persistés.',
  'settings.saveSuccessPreview': 'Aperçu web : paramètres appliqués à l’interface (non persistés).',
  'settings.saveSuccess': 'Paramètres enregistrés.',
  'settings.errorInterval': 'Entrez un nombre entier entre 0 et 10 080 minutes.',
  'settings.errorRetain': 'Entrez un nombre entier entre 1 et 50.',
  'settings.errorManifestHttps':
    'La source doit utiliser HTTPS (localhost est accepté pour les tests).',
  'settings.errorManifestCredentials': 'Les identifiants dans l’URL sont interdits.',
  'settings.errorManifestInvalid': 'L’URL de la source des versions est invalide.',

  // Messages du mode aperçu web (faux backend de lib/tauri.ts).
  'preview.commandUnavailable':
    'Mode aperçu web : la commande « {command} » nécessite l’application de bureau Tauri. Aucune action réelle n’a été effectuée.',
  'preview.detectFake': 'Aperçu web : détection fictive, aucune installation réelle analysée.',
  'preview.validateFake':
    'Aperçu web : validation fictive. Lancez l’application Tauri pour valider un dossier réel.',
  'preview.hashUnavailable': 'indisponible en aperçu',
  'preview.inspectFake': 'Aperçu web : inspection fictive, aucun fichier n’a été analysé.',
  'preview.logsFake':
    'Aperçu web : journaux fictifs affichés pour le développement de l’interface.',
  'preview.logWarningExample': 'Exemple d’avertissement (donnée fictive).',
  'preview.logErrorExample': 'Exemple d’erreur (donnée fictive).',
  'preview.pickFolderUnavailable':
    'Mode aperçu web : la boîte de dialogue de fichiers est indisponible. Saisissez le chemin manuellement dans le champ texte.',
  'preview.pickZipUnavailable':
    'Mode aperçu web : la boîte de dialogue de fichiers est indisponible. Saisissez le chemin de l’archive manuellement.',
  'preview.appUpdateUnavailable':
    'Mode aperçu web : les mises à jour de l’application nécessitent l’application de bureau Tauri. Aucune action réelle n’a été effectuée.',

  // Boîtes de dialogue natives (lib/tauri.ts).
  'dialog.chooseZipTitle': 'Choisir l’archive ZIP de l’addon',
  'dialog.zipFilterName': 'Archive ZIP',
};
