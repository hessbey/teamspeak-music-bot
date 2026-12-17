# Regarder une vidéo ensemble dans TeamSpeak 6

**Proposition à discuter.** Le bot prend déjà en charge YouTube, Twitch, Kick et TikTok.
Les fonctions ci-dessous restent à développer. Elles visent les contenus que tu peux
partager avec toutes les personnes admises dans le live.

## Le parcours que je recommande

Dans **Vidéo**, garder le lien comme choix par défaut. Afficher **Fichier** ou
**Médiathèque** uniquement si l'administrateur a activé la source et si le membre y a accès.
Le spectateur continue à cliquer sur **Rejoindre** dans TeamSpeak.

| Situation | Choix proposé | Ce qui doit rester allumé |
| --- | --- | --- |
| Un film est déjà sur le serveur du bot | Dossier vidéo local en lecture seule | Le serveur |
| Une vidéo se trouve sur ton PC | Envoi temporaire depuis le navigateur | Ton PC jusqu'à la fin du transfert, puis le serveur |
| Les films et séries sont déjà catalogués | Connecteur Jellyfin ou Plex | Le bot et le serveur de médias |

## MP4

**Dossier local.** Monter un seul dossier en lecture seule dans le conteneur, par exemple
`./videos:/media:ro`. Le bot présente une liste de noms et de durées. Le navigateur ne
soumet qu'un identifiant de fichier. Refuser les chemins fournis par le client et les
liens symboliques sortant du dossier. C'est la première option que je développerais
pour un serveur où les fichiers sont déjà présents.

**Envoi depuis le PC.** Glisser le fichier dans la page, suivre sa progression, puis
cliquer sur **Lancer le live**. Le bot pourrait vérifier les pistes avec ffprobe et
afficher la durée et les langues avant le départ. Attendre la fin du transfert simplifie
la lecture des MP4 dont l'index est en fin de fichier et permet au PC de se déconnecter.
Un fichier de 2 Go demande au minimum 2 min 40 s à 100 Mbit/s en envoi, ou 13 min 20 s
à 20 Mbit/s. Le débit montant du PC compte autant que la connexion du serveur.

Prévoir un quota, une limite par fichier, un nom généré, un stockage hors du site web,
une validation du contenu et une suppression à l'arrêt, à l'expiration et après un redémarrage
interrompu. Le bot devrait écrire par morceaux sur disque. Pour les gros fichiers,
prévoir une reprise du transfert. Voir les [recommandations OWASP sur les fichiers envoyés](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html).

## Jellyfin en premier

1. L'administrateur saisit l'adresse de Jellyfin dans les réglages avancés et clique sur
   **Connecter**. Le bot affiche un code à valider avec [Quick Connect](https://jellyfin.org/docs/general/server/quick-connect/).
2. Utiliser un compte dédié sans administration ni suppression. Dans Jellyfin, désactiver
   l'accès à toutes les bibliothèques et sélectionner uniquement les dossiers partageables,
   par exemple « Soirées TS ». Les [droits Jellyfin](https://jellyfin.org/docs/general/server/users/adding-managing-users/)
   permettent cette séparation.
3. Dans le tableau de bord, l'utilisateur autorisé cherche un titre, choisit une affiche,
   une saison et un épisode si nécessaire, puis la langue et les sous-titres.
4. Le bot demande les [informations de lecture](https://github.com/jellyfin/jellyfin/blob/master/Jellyfin.Api/Controllers/MediaInfoController.cs)
   du média et ouvre une seule source. Demander le fichier original quand FFmpeg peut le
   lire évite un encodage supplémentaire côté [Jellyfin](https://jellyfin.org/docs/general/post-install/transcoding/).
   Le bot adapte ensuite l'image et le son à TeamSpeak. Deux codecs négociés par les
   spectateurs peuvent nécessiter deux encodeurs partagés.
5. La pause, la reprise et le déplacement dans le film seraient communs. Les sous-titres
   incrustés seraient les mêmes pour tous. Pour une première version, privilégier les
   sous-titres texte et choisir la piste avant de lancer la séance.

**Droits à distinguer.** Le droit de lancer un lien public ne devrait pas donner accès
à une médiathèque privée. Par défaut, réserver la recherche et le lancement au propriétaire
et aux administrateurs nommés. Prévoir une autorisation explicite pour les autres membres.
Vérifier séparément les spectateurs admis à rejoindre une séance privée. Le salon peut
accueillir de nouvelles personnes pendant le film. Un compte de service ne vérifie pas
les droits Jellyfin individuels de chaque spectateur.

Les jetons restent côté serveur. Fournir une option de déconnexion et ne jamais transmettre
au navigateur ni au chat les adresses signées, chemins internes ou secrets. Dans les
statistiques, conserver la plateforme et les durées sans titre privé. Une seule progression
partagée pour le compte du bot évite de modifier l'historique personnel du propriétaire.

## Plex ensuite

Réutiliser l'écran de recherche et les contrôles. L'[API Plex Media Server](https://developer.plex.tv/pms/)
prévoit l'autorisation par code, la découverte des bibliothèques et l'accès aux médias.
Limiter le connecteur aux bibliothèques personnelles explicitement choisies.
Si le bot et Plex sont sur deux réseaux différents, vérifier les [conditions de lecture à distance](https://support.plex.tv/articles/requirements-for-remote-playback-of-personal-media/)
pour le serveur, le compte et le type de client utilisés avant de retenir cette solution.

## Publicités

Le bot ne lance pas un navigateur. Il reçoit une source pour le groupe. Les éléments
affichés uniquement par une page web ne sont pas capturés. Une publicité déjà présente
dans les images ou le son peut être diffusée à tous les spectateurs.

| Cas | Recommandation |
| --- | --- |
| Annonce du lecteur YouTube | Ne pas promettre une lecture sans publicité. [YouTube](https://support.google.com/youtube/answer/14129599?hl=fr) indique que le blocage peut interrompre la lecture. |
| Sponsor inclus par le créateur dans une vidéo YouTube | Option désactivée par défaut. Consulter les horodatages communautaires de [SponsorBlock](https://sponsor.ajay.app/) et sauter ensemble les segments de sponsoring identifiés. Prévoir les erreurs de marquage et l'absence de données. |
| Direct Twitch | Certains segments publicitaires sont intégrés au flux HLS. Le [lecteur Streamlink](https://github.com/streamlink/streamlink/blob/master/src/streamlink/plugins/twitch.py) reconnaît ces marqueurs. Si les images originales sont absentes, masquer le segment laisse un trou. [Twitch](https://help.twitch.tv/s/article/twitch-turbo-guide?language=en_US) précise que les lecteurs tiers ne récupèrent pas toujours les avantages Turbo. |
| Kick et TikTok | Tester par plateforme. [Kick](https://help.kick.com/en/articles/15300357-advertising-on-kick-for-viewers) décrit des pauses variables. Pour une vidéo TikTok individuelle, le bot ne parcourt pas le fil. Un placement de produit déjà filmé reste visible. |

Pour les vidéos à la demande, la fonction de saut doit conserver la synchronisation
audio et vidéo et la continuité de la diffusion. L'option de retrait de segments de
[yt-dlp](https://github.com/yt-dlp/yt-dlp/blob/master/README.md#sponsorblock-options)
traite des fichiers téléchargés. Le bot lit actuellement YouTube en flux continu.
Pour les directs, privilégier la stabilité et la reprise après les changements de format.
