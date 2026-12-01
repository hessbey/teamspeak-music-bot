<div align="center">

# WEJDENE

**Bot musical pour TeamSpeak 3 et TeamSpeak 6, avec un tableau de bord web**

<sub>ts-music : WEJDENE est le pseudo du bot par défaut</sub>

Un lien YouTube, Spotify ou Apple Music dans le chat, et le bot le joue dans votre canal.<br>
Tout se pilote depuis TeamSpeak ou depuis un tableau de bord web en pixel art.

[![CI](https://github.com/hessbey/ts-music/actions/workflows/ci.yml/badge.svg)](https://github.com/hessbey/ts-music/actions/workflows/ci.yml)
![TeamSpeak 3 | 6](https://img.shields.io/badge/TeamSpeak-3%20%7C%206-2580c3)
![Docker](https://img.shields.io/badge/Docker-Compose-2496ed?logo=docker&logoColor=white)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-green)](LICENSE)

[English](README.md) · **Français**

[Installation](#installation) · [Commandes](#commandes) · [Tableau de bord](#tableau-de-bord) · [Blind test](#blind-test) · [Configuration](#configuration) · [Dépannage](#dépannage) · [Développement](#développement)

<img src="docs/images/screenshot-music.jpg" alt="Tableau de bord : titre en cours de lecture" width="100%">

</div>

## Sommaire

- [Fonctionnalités](#fonctionnalités)
- [Prérequis](#prérequis)
- [Installation](#installation)
- [Commandes](#commandes)
- [Tableau de bord](#tableau-de-bord)
- [Blind test](#blind-test)
- [Playlists et statistiques](#playlists-et-statistiques)
- [Configuration](#configuration)
- [Sécurité](#sécurité)
- [D'où vient la musique](#doù-vient-la-musique)
- [Mise à jour](#mise-à-jour)
- [Dépannage](#dépannage)
- [Installation sans Docker](#installation-sans-docker)
- [Développement](#développement)
- [Contribuer](#contribuer)
- [Licence et logiciels tiers](#licence-et-logiciels-tiers)

## Fonctionnalités

- **Sources** : YouTube et YouTube Music (vidéos, playlists, recherche), Spotify et Apple Music
  (titres, albums, playlists), SoundCloud et tout ce que lit [yt-dlp](https://github.com/yt-dlp/yt-dlp).
- **Lecture** : file d'attente, enchaînement sans blanc, volume, mélange, répétition,
  égalisation du volume en option.
- **Paroles en mode karaoké** : la ligne chantée suit la musique dans le tableau de bord ; un
  clic sur une ligne y déplace la lecture.
- **Bibliothèque** : import de playlists YouTube, Spotify, Apple Music et SoundCloud, à rejouer en
  un clic.
- **Statistiques** : titres les plus joués, activité par jour et par heure, et classement des
  membres (qui écoute le plus longtemps, qui met le plus de musique, qui passe le plus de titres).
- **Blind test** : parties lancées depuis le tableau de bord sur les playlists de la bibliothèque,
  réponses tapées sur le site, points selon la rapidité et classement permanent.
- **Tableau de bord web** en pixel art : lecture, file, playlists, statistiques et tous les
  réglages. Chacun s'y connecte avec un code reçu du bot dans TeamSpeak ; le mot de passe reste
  l'accès administrateur.
- **Automatismes** : pause quand le canal est vide, arrêt après un délai, retour au canal de départ.
- **Discret si besoin** : les messages dans le chat public peuvent être désactivés ; le bot répond
  alors en privé.
- **Thème de Noël** : décor de saison facultatif pour tout le tableau de bord.

## Prérequis

- Une machine allumée en permanence : NAS, mini-PC, Raspberry Pi 4/5 en 64 bits, ou serveur.
- [Docker](https://docs.docker.com/get-docker/) avec Docker Compose v2 (commande
  `docker compose`) et [Git](https://git-scm.com/downloads). Sur certains NAS, les commandes
  `docker` se lancent avec `sudo`.
- Un serveur TeamSpeak 3 ou TeamSpeak 6 que le bot peut rejoindre.

> [!TIP]
> YouTube bloque souvent les serveurs loués (VPS). Le bot fonctionne mieux sur une machine
> installée à domicile (NAS, mini-PC). Voir [YouTube bloque le bot](#youtube-bloque-le-bot).

## Installation

**1. Lancer le bot**

```bash
git clone https://github.com/hessbey/ts-music.git
cd ts-music
docker compose up -d
```

L'image toute prête (`ghcr.io/hessbey/ts-music`, Linux x86-64) est téléchargée : rien à compiler.
Pour la construire à partir du code source, utiliser `docker compose up -d --build` (10 à 30
minutes la première fois).

**2. Récupérer le mot de passe du tableau de bord**

Patienter une à deux minutes après le démarrage (le conteneur met d'abord yt-dlp à jour), puis :

```bash
docker compose logs musicbot | grep "Initial dashboard password"
```

Il est aussi lisible avec `sudo cat data/dashboard-initial-password.txt` tant qu'il n'a pas été
changé.

**3. Connecter le bot à TeamSpeak**

Ouvrir `http://<ip-de-la-machine>:8080`, se connecter, puis dans **Réglages** :

- **Serveur TeamSpeak** : adresse du serveur (et son mot de passe s'il en a un), et si besoin le
  canal à rejoindre ;
- **Mot de passe** : remplacer le mot de passe initial.

Le bot rejoint le serveur dès l'enregistrement, dans le canal par défaut (ou celui indiqué dans
**Canal à rejoindre**). Rejoindre ce canal, puis écrire dans son chat :

```
!play https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

**4. Choisir les administrateurs**

Par défaut, tout utilisateur TeamSpeak peut utiliser toutes les commandes du chat. Chaque
administrateur envoie `!uid` au bot, puis ses identifiants sont ajoutés dans
**Réglages › Chat et commandes › Administrateurs**. Voir [Administrateurs](#administrateurs).

## Commandes

À écrire dans le chat du canal du bot, ou en message privé au bot (le `!` y est facultatif et un
lien seul est joué directement). Le préfixe `!` se change dans les réglages. La plupart des
commandes ont aussi des alias français (`!joue`, `!suivant`, `!aide`…).

| Commande | Effet |
|---|---|
| `!play <lien ou recherche>` | Joue, ou ajoute à la file. Sans argument : reprend la lecture |
| `!playnext <lien ou recherche>` | Ajoute en tête de file |
| `!skip [n]` | Passe au titre suivant, ou saute *n* titres |
| `!pause` · `!resume` | Met en pause · reprend |
| `!queue` · `!np` | Affiche la file · le titre en cours |
| `!shuffle` · `!loop [off\|titre\|file]` | Mélange la file · règle la répétition |
| `!remove <n>` | Retire le titre n° *n* de la file |
| `!lyrics [artiste - titre]` | Envoie les paroles en message privé |
| `!playlists` · `!playlist <n° ou nom> [mélange]` | Liste les playlists enregistrées · en ajoute une à la file (mélangée en option) |
| `!stats` | Statistiques des 30 derniers jours |
| `!stop` · `!clear` | Arrête et vide la file · vide la file ¹ |
| `!volume [0-100\|+10\|-10]` | Affiche ou règle le volume ¹ |
| `!join` | Fait venir le bot dans votre canal ¹ |
| `!import <liens…>` | Importe des playlists dans la bibliothèque ² |
| `!uid` | Affiche votre identifiant TeamSpeak |
| `!connexion` | Envoie un code de connexion au tableau de bord (en message privé au bot uniquement) |
| `!help` | Liste des commandes |

¹ Réservées aux administrateurs si une liste d'administrateurs est définie (voir
[Administrateurs](#administrateurs)). Passer plusieurs titres d'un coup (`!skip 3`) est aussi réservé aux administrateurs.<br>
² Ouverte à tous, depuis n'importe quel canal (5 liens au plus à la fois pour un membre). Un lien
déjà importé ne met sa playlist à jour que pour les administrateurs et la personne qui l'a ajoutée
(voir [Droits](#droits)).

Les commandes qui agissent sur la musique (`!play`, `!playnext`, `!skip`, `!pause`, `!resume`,
`!stop`, `!clear`, `!shuffle`, `!remove`, `!loop`, `!playlist`, `!volume <n>`, et un lien collé en
message privé) demandent d'être dans le canal du bot, administrateurs compris. Les autres
fonctionnent depuis n'importe quel canal. Pendant un [blind test](#blind-test), les commandes
musicales (sauf `!volume`) et `!join` sont refusées, et `!np`, `!queue` et `!lyrics` ne révèlent
rien du titre joué.

## Tableau de bord

Accessible sur le port **8080**, depuis un ordinateur ou un téléphone du réseau local.

| Page | Contenu |
|---|---|
| **Musique** | Titre en cours, contrôles, volume, file d'attente (glisser-déposer), canaux, paroles karaoké |
| **Playlists** | Import d'un ou plusieurs liens, bibliothèque, lecture, mise à jour |
| **Blind test** | Lancement d'une partie, salle d'attente, réponses, classement en direct, podium |
| **Statistiques** | Chiffres clés, écoute par jour et par heure, palmarès, membres, tableau d'honneur du blind test, dernières écoutes |
| **Réglages** | Serveur, chat et commandes, audio, automatismes, sources, Spotify, accès, mot de passe, décor de saison, animations, zone dangereuse |

<p>
  <img src="docs/images/screenshot-playlists.jpg" alt="Page Playlists" width="49%">
  <img src="docs/images/screenshot-stats.jpg" alt="Page Statistiques : classement des membres" width="49%">
</p>

Dans le karaoké, un clic sur une ligne des paroles (ou Entrée sur la ligne choisie au clavier)
avance ou recule la musique jusqu'à cette ligne, sans quitter la pause ; c'est possible avec les
mêmes droits que la pause, hors blind test et hors direct.

Les animations sont activées par défaut ; le bouton en haut à droite les réduit ou les coupe.

### Connexion au tableau de bord

La page de connexion propose deux méthodes :

- **Par TeamSpeak** : taper son pseudo TeamSpeak (les pseudos connectés sont proposés), puis le
  code à 6 chiffres que le bot envoie en message privé. Le code est valable 5 minutes, pour une
  seule connexion, avec 3 essais. S'il n'arrive pas, envoyer `!connexion` au bot en message privé,
  puis choisir « J'ai reçu un code par !connexion ».
- **Mot de passe administrateur** : accès complet, réglages et mot de passe du tableau de bord
  compris. Il fonctionne aussi quand le bot n'est pas connecté à TeamSpeak.

Une session TeamSpeak suit l'identité de la personne, pas son pseudo. Elle se ferme une quinzaine
de secondes après son départ du serveur, ou au bout d'une minute si le bot ne peut plus vérifier sa
présence (bot déconnecté).

> [!NOTE]
> Ouvrir le tableau de bord à Internet rend visibles les pseudos connectés sur la page de connexion.

### Droits

Trois rôles, affichés en cliquant sur son nom en haut du tableau de bord (avec son identifiant
TeamSpeak et un bouton pour le copier) :

- **Membre** : toute personne connectée par TeamSpeak qui n'est pas administrateur.
- **Administrateur du bot** : personne dont l'identifiant figure dans
  **Réglages › Chat et commandes › Administrateurs** (voir [Administrateurs](#administrateurs)).
- **Mot de passe administrateur** : connexion par le mot de passe du tableau de bord.

| Action | Membre | Administrateur du bot | Mot de passe administrateur |
|---|---|---|---|
| Voir la lecture, la file, les playlists, les statistiques, les paroles | ✓ | ✓ | ✓ |
| Jouer, mettre en pause, passer, se déplacer dans le titre, mélanger, réorganiser la file, ajouter une playlist à la file | ✓ ¹ | ✓ ¹ | ✓ |
| Lancer un blind test, y jouer | ✓ ¹ | ✓ ¹ | ✓ |
| Arrêter, vider la file, régler le volume, remplacer la file par une playlist | | ✓ ¹ | ✓ |
| Faire venir le bot | | dans son propre canal | dans tout canal |
| Ajouter des playlists à la bibliothèque (import de liens, enregistrement de la file) | ✓ ³ | ✓ | ✓ |
| Mettre à jour, renommer, supprimer une playlist | celles qu'il a ajoutées | ✓ | ✓ |
| Réglages du bot (serveur, chat, audio, automatismes, sources, accès, thème de Noël) | | ✓ ² | ✓ |
| Remettre à zéro les statistiques et le classement du blind test | | ✓ ² | ✓ |
| Changer le mot de passe du tableau de bord | | | ✓ |

¹ Depuis le canal du bot dans TeamSpeak, comme les commandes. Hors du canal, le tableau de bord
reste consultable en lecture seule.<br>
² Un administrateur ne peut pas retirer son propre identifiant de la liste des administrateurs
(seul le mot de passe le peut). Les garde-fous des réglages s'appliquent à tous : impossible de
retirer sa propre adresse des réseaux autorisés, et les champs imposés par une variable
d'environnement ne changent pas.<br>
³ Depuis n'importe quel canal, comme `!import` : ajouter une playlist ne touche pas à la musique.
Pour un membre : 5 liens au plus par import, un seul import de membre à la fois (celui des
administrateurs n'est pas concerné), 20 playlists au plus à son nom, et les 20 dernières places de
la bibliothèque (200 playlists) restent aux administrateurs.

Le bot retient qui a ajouté chaque playlist (« Ajoutée par … » sur sa carte). Les playlists ajoutées
avant qu'il le retienne, ou par le mot de passe administrateur, restent modifiables par les
administrateurs seulement.

Quand la liste des administrateurs est **vide**, tout le monde a les droits de la colonne
« Administrateur du bot » pour la musique et les playlists, mais pas les réglages ni les remises à
zéro : il faut alors se connecter une fois par mot de passe administrateur et ajouter les
identifiants dans **Réglages › Chat et commandes › Administrateurs**.

### Thème de Noël

**Réglages › Décor de saison › Thème de Noël** habille tout le tableau de bord pour les fêtes :
neige qui tombe, guirlande lumineuse sous l'en-tête, houx près des titres, neige sur les cartes,
village et platine décorés, couleurs rouge, vert sapin et or. Le choix vaut pour tout le monde,
page de connexion comprise : dès qu'il est changé, toutes les pages ouvertes basculent sans
recharger, en une seconde (une demi-minute au plus sur la page de connexion). La neige passe
derrière les cartes et les textes, jamais dessus. Il est désactivé par défaut et ne s'active jamais
tout seul. Seuls le mot de passe administrateur et les administrateurs du bot peuvent le changer ;
les membres voient l'interrupteur grisé. La neige suit le réglage des animations : elle tombe avec
les animations complètes, plus lentement et plus clairsemée avec les animations réduites, et reste
immobile quand elles sont coupées.

### Temps d'écoute

<details>
<summary>Comment les statistiques décident qui écoute</summary>

Le temps d'écoute d'un membre est la musique réellement jouée (pauses exclues) pendant qu'il est
dans le canal du bot, le son non coupé et sans être marqué absent, et que le bot a le droit de
parler ; le micro coupé n'empêche pas d'écouter.

Mettre le bot en sourdine pour soi seul n'est pas signalé au bot : pendant qu'il joue, il demande
au serveur, toutes les 5 s environ, le son reçu par chacun, et ne compte pas qui en reçoit moins de
la moitié, une fois mise à part la voix des autres personnes du canal (que le bot reçoit lui
aussi). Quand quelqu'un parle presque sans arrêt, le bot ne peut pas trancher et garde sa dernière
décision : une sourdine commencée à ce moment n'est repérée qu'une fois que cette personne se tait.
Il faut pour cela que le serveur l'autorise à lire les informations de connexion des clients (voir
[Permissions TeamSpeak conseillées](#permissions-teamspeak-conseillées)) ; sinon, ce temps compte
encore. Seule la baisse du volume du bot dans son propre client reste invisible.

Le nombre d'auditeurs noté dans l'historique et la liste « avec … » de la page Musique suivent la
même règle.

</details>

## Blind test

Sur la page **Blind test** du tableau de bord : choisir une ou plusieurs playlists de la
bibliothèque, le nombre de manches (10 par défaut), leur durée (30 secondes) et la durée de la salle
d'attente (2 minutes, le temps que les autres arrivent sur le site). Le bot annonce la partie dans
son canal et chacun la rejoint avec le pseudo de son choix. Le lanceur peut démarrer plus tôt avec
**C'est parti**.

À chaque manche, le bot joue un extrait pris au hasard dans un titre (ni l'intro ni la fin). Il faut
trouver le **titre**, l'**artiste** et les éventuels **featurings** : les cases à trouver sont
affichées, et tout se tape dans un seul champ, dans n'importe quel ordre (« daft punk get lucky »
trouve l'artiste et le titre). Majuscules, accents et petites fautes de frappe sont acceptés, mais
le nom d'artiste doit être complet (« Pharrell » ne suffit pas pour « Pharrell Williams »). La
réponse s'affiche à la fin de la manche.

Points : 100 pour le titre, 80 pour l'artiste, 80 à partager entre les featurings. La valeur baisse
jusqu'à la moitié à la fin de la manche, et un bonus récompense les plus rapides quand plusieurs
joueurs s'affrontent. Le tableau d'honneur (page **Statistiques**) ne compte que les parties à deux
joueurs ou plus ; les parties jouées seul y sont signalées à part, et une partie où personne n'a
marqué ne donne ni victoire ni podium.

Le lanceur, les administrateurs et la connexion par mot de passe peuvent passer une manche ou
arrêter la partie ; si le lanceur s'absente plus d'une minute, tout joueur présent le peut.

Pendant une partie :

- le titre en cours et la file sont masqués partout ; la file est mise de côté et reprend à la fin,
  là où elle s'était arrêtée ;
- les commandes musicales sont refusées dans TeamSpeak et sur le tableau de bord ; le volume et les
  comportements automatiques restent réglables ;
- une playlist de la partie ne peut être ni consultée, ni supprimée, ni réimportée (tableau de
  bord, `!import`) ou resynchronisée, et les paroles ne sont pas disponibles.

La partie s'arrête d'elle-même si un changement des réglages du serveur impose une reconnexion,
si le bot est déconnecté plus de 10 secondes, si son canal reste vide 30 secondes, si personne ne
joue pendant 2 manches, ou si 5 titres d'affilée sont illisibles.

## Playlists et statistiques

- **Bibliothèque** : 200 playlists au plus, de 5000 titres chacune. Un lien
  `youtube.com/watch?v=…&list=…` importe toute la playlist depuis la page **Playlists** ou avec
  `!import` ; avec `!play`, seule la vidéo est jouée. Une playlist se met à jour depuis sa carte ;
  une liste lue en partie ne remplace jamais une liste plus longue déjà enregistrée.
- **Statistiques** : chaque écoute est ajoutée à `data/history.jsonl` ; le tableau de bord et
  `!stats` calculent les chiffres à la demande. Les statistiques se remettent à zéro dans
  **Réglages › Zone dangereuse** (une copie est gardée sous `history.jsonl.bak`), et le tableau
  d'honneur du blind test depuis la page **Statistiques** (une copie est gardée sous
  `blindtest.jsonl.bak`).

## Configuration

Tout se règle dans le tableau de bord, page **Réglages**. Aucun fichier n'est à modifier.

Ordre de priorité : variables d'environnement, puis tableau de bord (`data/settings.json`), puis
`data/config.toml` (facultatif, voir [`config.example.toml`](config.example.toml)). Une valeur
imposée par une variable d'environnement est verrouillée dans le tableau de bord.

### Dossier de données

Le dossier `data/` contient tout l'état du bot. Il est à conserver lors des mises à jour.

| Fichier | Contenu |
|---|---|
| `config.toml` | Configuration de base, facultative (voir plus bas) |
| `settings.json` | Réglages enregistrés depuis le tableau de bord (peut contenir les mots de passe du serveur et de Spotify ; lisible par son seul propriétaire) |
| `identity.json` | Identité TeamSpeak du bot (garde son UID, donc ses groupes et permissions) |
| `library.json` | Playlists importées (un fichier illisible est copié sous `library.json.bak`) |
| `history.jsonl` | Historique d'écoute, source des statistiques (copie `history.jsonl.bak` à la remise à zéro) |
| `blindtest.jsonl` | Parties de blind test, source du tableau d'honneur (copie `blindtest.jsonl.bak` à la remise à zéro) |
| `tmp/` | Fichiers temporaires du blind test, vidés au démarrage |
| `dashboard-initial-password.txt` | Mot de passe initial, supprimé dès qu'il est changé |

### Administrateurs

Par défaut, tout le monde peut utiliser toutes les commandes. Pour réserver les commandes
sensibles : chaque administrateur récupère son identifiant (en envoyant `!uid` au bot, ou en
cliquant sur son nom en haut du tableau de bord), puis les identifiants sont ajoutés, un par
ligne, dans **Réglages › Chat et commandes › Administrateurs** (les espaces autour sont ignorés).
Les mêmes droits s'appliquent sur le tableau de bord avec la connexion par TeamSpeak, et les
administrateurs listés y ont aussi accès aux réglages (voir [Droits](#droits)).

### Permissions TeamSpeak conseillées

Créer un groupe serveur pour le bot avec :

- `i_client_talk_power` suffisant pour parler dans son canal ;
- `b_client_ignore_antiflood` = 1, pour répondre à plusieurs commandes d'affilée ;
- `i_channel_subscribe_power` suffisant pour s'abonner à tous les canaux : le bot ne voit pas les
  personnes des canaux auxquels il ne peut pas s'abonner, qui ne peuvent alors pas se connecter au
  tableau de bord par TeamSpeak ;
- le droit de lire les informations de connexion des clients (commande `getconnectioninfo`,
  permise par défaut, même aux invités ; un serveur TeamSpeak 6 l'accepte même d'un groupe sans
  aucune permission), pour repérer qui a mis le bot en sourdine pour lui seul. S'il manque, le
  journal du bot le signale une fois, avec la permission manquante donnée par le serveur, et ce
  temps compte comme écoute.

### Variables d'environnement

Facultatives. Avec Docker, les déclarer dans un fichier `docker-compose.override.yml` placé à côté
de `docker-compose.yml` (qui reste ainsi intact pour les mises à jour), puis relancer avec
`docker compose up -d` :

```yaml
services:
  musicbot:
    environment:
      TS_ADDRESS: "ts.example.com"
      TS_CHANNEL: "Musique"
```

Un `$` dans une valeur s'écrit `$$`. Une valeur vide est ignorée.

| Variable | Réglage |
|---|---|
| `TS_ADDRESS`, `TS_PASSWORD` | Adresse et mot de passe du serveur TeamSpeak |
| `TS_NICKNAME` | Pseudo du bot (par défaut `WEJDENE`, de 3 à 30 caractères) |
| `TS_CHANNEL`, `TS_CHANNEL_PASSWORD` | Canal rejoint au démarrage (`Parent/Enfant` pour un sous-canal) et son mot de passe |
| `SPOTIFY_CLIENT_ID`, `SPOTIFY_CLIENT_SECRET` | Identifiants d'une application Spotify : facultatifs et rarement utiles (voir [Spotify](#spotify)) |
| `DASHBOARD_PASSWORD` | Mot de passe du tableau de bord (il ne se change alors plus depuis le tableau de bord) |
| `CONFIG` | Chemin du fichier de configuration (par défaut `./config.toml` ; `/data/config.toml` dans l'image Docker). L'option `-c`/`--config` est prioritaire |
| `RUST_LOG` | Niveau du journal (par défaut `info` ; `debug` montre aussi les avertissements de la bibliothèque TeamSpeak) |
| `YTDLP_AUTO_UPDATE` | Image Docker seulement : `0` pour ne pas mettre yt-dlp à jour au démarrage (par défaut `1`) |

### Fichier de configuration

`data/config.toml` est facultatif. Copier [`config.example.toml`](config.example.toml), qui décrit
chaque clé, et ne garder que les lignes à changer. Les clés marquées « fichier seul » ne se
changent pas depuis le tableau de bord.

| Section | Clé | Défaut | Remarques |
|---|---|---|---|
| `[server]` | `address` | `""` | Nom de domaine ou IP, suivi de `:port` s'il n'est pas 9987 |
| | `password` | `""` | Mot de passe du serveur |
| | `nickname` | `"WEJDENE"` | De 3 à 30 caractères |
| | `channel`, `channel_password` | `""` | Canal rejoint au démarrage ; vide = canal par défaut |
| | `identity_file` | `"identity.json"` | Fichier seul ; relatif au dossier de la configuration |
| | `identity_level` | `8` | Fichier seul ; niveau de sécurité de l'identité (20 au plus) |
| `[bot]` | `command_prefix` | `"!"` | De 1 à 5 caractères |
| | `listen_server_chat` | `false` | Lire aussi les commandes du chat du serveur |
| | `public_messages` | `true` | `false` : ne jamais écrire dans le chat du canal ou du serveur, répondre en privé |
| | `announce_tracks` | `true` | Annoncer chaque nouveau titre dans le chat du canal |
| | `max_queue` | `1000` | De 1 à 10000 |
| | `max_playlist` | `300` | Titres ajoutés depuis une playlist ou un album, de 1 à 5000 |
| | `admins` | `[]` | UID TeamSpeak des administrateurs du bot |
| `[audio]` | `volume` | `50` | Volume au démarrage (de 0 à `max_volume`) |
| | `max_volume` | `100` | Volume maximal accepté par `!volume` |
| | `bitrate_kbps` | `96` | Débit Opus, de 32 à 192 |
| | `normalize` | `false` | Égaliser le volume entre les titres (filtre ffmpeg `loudnorm`) |
| | `buffer_seconds` | `10` | Audio préparé à l'avance, de 2 à 60 |
| `[tools]` | `ytdlp`, `ffmpeg` | `"yt-dlp"`, `"ffmpeg"` | Fichier seul ; chemins des outils |
| | `cookies_file` | `""` | Fichier de cookies YouTube, voir [YouTube bloque le bot](#youtube-bloque-le-bot) |
| | `ytdlp_args` | `[]` | Options yt-dlp supplémentaires (le tableau de bord n'accepte qu'une liste sûre) |
| | `proxy` | `""` | Proxy pour YouTube, par exemple `socks5://127.0.0.1:1080` |
| | `soundcloud_fallback` | `false` | Jouer depuis SoundCloud quand YouTube refuse la machine |
| | `youtube_music` | `true` | Chercher d'abord sur YouTube Music (versions officielles des albums) |
| `[spotify]` | `client_id`, `client_secret` | `""` | Identifiants facultatifs d'une application Spotify |
| `[idle]` | `pause_when_alone` | `true` | Pause quand le canal du bot est vide, reprise au retour de quelqu'un |
| | `stop_when_alone_minutes` | `15` | Arrêt et file vidée ; `0` = jamais (1440 au plus) |
| | `return_home_minutes` | `10` | Retour au canal de départ sans musique ; `0` = jamais (1440 au plus) |
| | `away_minutes` | `10` | Statut « absent » sans musique ; `0` = jamais (1440 au plus) |
| `[dashboard]` | `enabled` | `true` | Fichier seul ; `false` désactive le tableau de bord |
| | `listen` | `"0.0.0.0:8080"` | Fichier seul ; adresse d'écoute |
| | `password` | `""` | Fichier seul ; vide = géré depuis le tableau de bord (conseillé) |
| | `allowed_networks` | réseaux locaux et Tailscale | Liste CIDR, voir [Sécurité](#sécurité) |
| | `session_hours` | `168` | Durée d'une session, de 1 à 2160 heures |
| | `trusted_proxies` | `[]` | Reverse proxys dont l'en-tête `X-Forwarded-For` est cru (CIDR) |
| `[ui]` | `noel` | `false` | Thème de Noël |

Ligne de commande : `ts-music-bot [-c|--config <fichier>]`, et `ts-music-bot --version`.

### Derrière un reverse proxy

Pour publier le tableau de bord derrière Nginx Proxy Manager, Traefik ou un autre proxy, créer
un fichier `docker-compose.override.yml` à côté de `docker-compose.yml`, en remplaçant
`nginx-proxy-manager_default` par le nom réel du réseau du proxy (visible avec `docker network ls`) :

```yaml
services:
  musicbot:
    networks:
      - nginx-proxy-manager_default

networks:
  nginx-proxy-manager_default:
    external: true
```

Relancer avec `docker compose up -d`, puis faire pointer le proxy vers `http://ts-music-bot:8080`.
Le proxy doit transmettre l'en-tête `Host` d'origine et, en HTTPS, `X-Forwarded-Proto: https`
(le cookie de session est alors marqué `Secure`). Nginx Proxy Manager, Traefik et Caddy le font
par défaut.

Indiquer ensuite l'adresse du proxy dans **Réglages › Accès au tableau de bord › Proxys de
confiance** (`dashboard.trusted_proxies`, au format CIDR, par exemple le réseau Docker du proxy).
Le bot lit alors l'adresse des visiteurs dans `X-Forwarded-For` et le filtrage par réseau
s'applique à elle. Le proxy doit ajouter l'adresse de son client à cet en-tête (ou le remplacer),
jamais le laisser passer tel quel : Nginx Proxy Manager, Traefik et Caddy le font par défaut, un
nginx écrit à la main demande `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`.
`X-Real-IP` n'est pas lu : derrière un proxy qui ne pose que lui, un visiteur choisirait son adresse
en envoyant son propre `X-Forwarded-For`.

> [!NOTE]
> Sans ce réglage, le bot voit l'adresse du proxy et non celle des visiteurs : toutes les limites
> (mot de passe, codes TeamSpeak, autocomplétion des pseudos) visent l'adresse du proxy, donc tous
> les visiteurs à la fois. Si le tableau de bord est accessible depuis Internet, protéger aussi
> l'accès au niveau du proxy (liste d'accès, VPN).

## Sécurité

- Mot de passe du tableau de bord obligatoire (au choix, sans règle imposée), stocké sous forme
  d'empreinte Argon2id. Au premier démarrage, un mot de passe aléatoire est créé et gardé dans
  `data/dashboard-initial-password.txt` ; il est affiché dans le journal à chaque démarrage tant
  qu'il n'a pas été changé et reste dans le journal du conteneur jusqu'à sa rotation, d'où
  l'intérêt de le changer dès la première connexion.
- Après 5 échecs en 15 minutes, l'adresse est bloquée jusqu'à la fin de ces 15 minutes.
- Codes de connexion TeamSpeak : 6 chiffres, valables 5 minutes, 3 essais, envoyés seulement à
  une personne connectée au serveur. Les codes faux bloquent l'adresse (5 en 15 minutes), puis la
  connexion par code de la personne visée, qui est prévenue en privé et garde `!connexion`.
- Accès limité par défaut aux réseaux locaux et à Tailscale (`100.64.0.0/10`). Pour un accès à
  distance, un VPN est préférable à l'ouverture du port 8080 sur Internet.
- Les mots de passe (serveur, Spotify) ne sont jamais renvoyés au navigateur.

> [!WARNING]
> `allowed_networks` est une seconde barrière derrière le mot de passe, pas un pare-feu. Avec le
> `docker-compose.yml` fourni, Docker publie le port 8080 sur toutes les interfaces, et les
> connexions relayées par Docker (clients IPv6 notamment) peuvent arriver dans le conteneur avec la
> passerelle Docker pour adresse, qui fait partie de la plage autorisée `172.16.0.0/12`. Les ports
> publiés par Docker contournent aussi les pare-feu comme ufw. Sur une machine joignable depuis
> Internet, publier le port sur une seule adresse, par exemple `"127.0.0.1:8080:8080"` derrière un
> reverse proxy, ou l'adresse locale ou Tailscale de la machine. Le faire dans
> `docker-compose.override.yml`, pour que les mises à jour continuent de fonctionner (`!override`
> remplace la liste au lieu de la compléter ; Docker Compose 2.24 ou plus récent) :
>
> ```yaml
> services:
>   musicbot:
>     ports: !override
>       - "127.0.0.1:8080:8080"
> ```

Toute personne autorisée à ajouter de la musique peut faire ouvrir n'importe quel lien `http(s)`
au bot via yt-dlp, y compris des adresses du réseau local du bot. Ne confier le bot qu'à des
personnes de confiance, sur un réseau où c'est acceptable.

Pour signaler une faille, voir [SECURITY.md](SECURITY.md) (en anglais).

## D'où vient la musique

- **YouTube et YouTube Music** : la lecture passe par [yt-dlp](https://github.com/yt-dlp/yt-dlp),
  qui télécharge le flux audio, décodé par [ffmpeg](https://ffmpeg.org) puis encodé en Opus pour
  TeamSpeak. yt-dlp a besoin de [Deno](https://deno.com) pour YouTube (fourni dans l'image Docker)
  et se met à jour à chaque démarrage du conteneur, car YouTube change souvent.
- **Spotify et Apple Music** ne permettent pas de diffuser leur audio. Le bot ne lit que les
  informations publiques (titre, artiste, durée) et joue la version officielle trouvée sur YouTube
  Music (même durée), sinon la meilleure correspondance sur YouTube.
- **SoundCloud et les autres sites** lus par yt-dlp sont joués directement. Avec
  `soundcloud_fallback` (désactivé par défaut), les titres sont cherchés sur SoundCloud quand
  YouTube refuse la machine.
- **Les paroles** viennent de [LRCLIB](https://lrclib.net), un service gratuit sans compte.

### Spotify

Les playlists et albums Spotify sont lus en entier, sans compte ni identifiants, comme le lecteur
web de Spotify les montre à un visiteur non connecté : le bot lit la page publique d'intégration,
puis le reste de la liste page par page par les adresses internes du lecteur web. Seuls les titres
retirés de Spotify et les épisodes de podcast sont laissés de côté (les fichiers locaux sont
cherchés par leur titre et leur artiste). Au-delà de 5000 titres, la suite d'une playlist n'est
pas importée.

Les identifiants `SPOTIFY_CLIENT_ID` / `SPOTIFY_CLIENT_SECRET` d'une application Spotify
([developer.spotify.com](https://developer.spotify.com/dashboard)) sont facultatifs et rarement
utiles. Ils servent d'abord pour les titres et albums (le code ISRC donne une meilleure
correspondance sur YouTube Music), en dernier recours pour les playlists : Spotify les limite aux
playlists du propriétaire de l'application, avec un compte Premium.

### Avertissement

Ce projet n'est ni affilié à TeamSpeak Systems, Spotify, Apple, Google/YouTube ou SoundCloud, ni
soutenu par eux ; les marques citées appartiennent à leurs propriétaires. La lecture de Spotify
sans compte repose sur des adresses non officielles et non documentées du lecteur web, qui peuvent
cesser de fonctionner ou changer à tout moment. Chacun reste responsable du respect des
conditions d'utilisation des plateformes et du droit d'auteur, en particulier pour ce qu'il fait
écouter aux autres. L'option des cookies YouTube s'utilise avec un compte secondaire, à ses
risques. Le logiciel est fourni « tel quel », sans aucune garantie (voir [LICENSE](LICENSE)).

## Mise à jour

```bash
git pull
docker compose pull
docker compose up -d
```

Le dossier `data/` est conservé. Pour une image construite soi-même : `git pull` puis
`docker compose up -d --build`. yt-dlp se met aussi à jour à chaque démarrage du conteneur
(désactivable avec `YTDLP_AUTO_UPDATE=0`).

## Dépannage

### YouTube bloque le bot

Message : `Sign in to confirm you're not a bot`. YouTube refuse l'adresse IP de la machine,
en général un serveur loué. Solutions, de la plus simple à la plus technique :

1. faire tourner le bot sur une machine installée à domicile ;
2. faire passer YouTube par une autre connexion avec un proxy (**Réglages › YouTube et sources**) ;
3. fournir les cookies d'un compte YouTube secondaire : fichier au format Netscape placé dans
   `data/` sous un nom en `.txt` (par exemple `data/cookies.txt`), puis son nom seul
   (`cookies.txt`) indiqué dans **Réglages › YouTube et sources › Fichier cookies**.

### Autres problèmes

| Problème | Solution |
|---|---|
| Le bot est connecté mais muet | Vérifier qu'il a un pouvoir de parole suffisant et qu'il n'est pas mis en sourdine dans le client TeamSpeak. Il se met aussi en pause quand son canal est vide |
| Le bot ne répond pas | Il lit le chat de son canal et les messages privés, pas le chat du serveur, sauf si **Écouter le chat du serveur** est activé (**Réglages › Chat et commandes**). Vérifier aussi le préfixe (`!` par défaut) |
| Mot de passe du serveur refusé | Le corriger dans **Réglages › Serveur TeamSpeak** |
| Mauvais canal | Indiquer le nom exact (majuscules comprises) dans **Réglages › Serveur TeamSpeak › Canal à rejoindre** ; sous-canal : `Parent/Enfant` |
| Serveur TeamSpeak sur la même machine | Utiliser l'adresse IP locale de la machine (par exemple `192.168.1.20`) : `127.0.0.1` désigne le conteneur |
| `Permission denied` sur `/data` | `sudo chown -R 1000:1000 data` |
| Port 8080 déjà utilisé (`port is already allocated`) | Dans `docker-compose.override.yml`, mettre `ports: !override ["8081:8080"]` sous `services:` › `musicbot:` (voir l'avertissement de la section [Sécurité](#sécurité)), relancer `docker compose up -d` et ouvrir `http://<ip-de-la-machine>:8081` |
| Playlist Spotify incomplète (« seule une partie des titres a pu être lue ») | Spotify n'a pas laissé lire la suite cette fois (le journal du bot l'indique) : réessayer plus tard (bouton de resynchronisation sur la carte de la playlist, ou nouvel import du lien). Une liste lue en partie ne remplace jamais une liste plus longue déjà enregistrée. Aucun identifiant n'est nécessaire ; une clé Spotify n'aide que pour vos propres playlists |
| Pseudo introuvable à la connexion par TeamSpeak | Être connecté au serveur TeamSpeak, dans un canal auquel le bot peut s'abonner (voir [Permissions TeamSpeak conseillées](#permissions-teamspeak-conseillées)) ; sinon, utiliser le mot de passe |
| Tableau de bord en lecture seule | Rejoindre le canal du bot dans TeamSpeak, ou se connecter avec le mot de passe |
| Réglages refusés à un administrateur connecté par TeamSpeak | La liste des administrateurs est sans doute vide (tout le monde est alors administrateur pour les commandes, mais pas pour les réglages). Se connecter une fois par mot de passe et ajouter son identifiant (affiché en cliquant sur son nom en haut du tableau de bord) dans **Réglages › Chat et commandes › Administrateurs** |
| Blind test arrêté : « Plus assez de titres lisibles » | YouTube refuse sans doute la machine : voir [YouTube bloque le bot](#youtube-bloque-le-bot) (avec le repli SoundCloud activé, les extraits passent par SoundCloud) |
| Mot de passe du tableau de bord perdu | `docker compose down`, puis `sudo sed -i '/"dashboard_password_hash"/d' data/settings.json`, puis `docker compose up -d` et refaire l'étape 2 de l'[installation](#installation) |

## Installation sans Docker

<details>
<summary>Compiler et lancer sous Linux</summary>

Prérequis : [Rust](https://rustup.rs) 1.95 ou plus récent (installé avec rustup),
[Node.js](https://nodejs.org) 22.18 ou plus récent, et [Deno](https://deno.com) dans le `PATH`
(utilisé par yt-dlp pour YouTube). Le reste s'installe avec apt :

```bash
sudo apt install -y build-essential cmake pkg-config libopus-dev libssl-dev ffmpeg python3-venv
python3 -m venv .venv && .venv/bin/pip install -U "yt-dlp[default]"

(cd dashboard && npm ci && npm run build)   # tableau de bord, intégré au binaire
cargo build --release
mkdir -p data
PATH="$PWD/.venv/bin:$PATH" ./target/release/ts-music-bot --config data/config.toml
```

Le mot de passe initial du tableau de bord s'affiche dans le terminal.

Pour un démarrage automatique, un service systemd prévu pour une installation dans
`/opt/ts-music-bot` est fourni : [`deploy/ts-music-bot.service`](deploy/ts-music-bot.service). Il
attend un utilisateur `musicbot`, ainsi que le binaire, un venv yt-dlp dans `venv/` et
`config.toml` dans `/opt/ts-music-bot` ; adapter les chemins pour une autre installation.

</details>

## Développement

- **Bot** : Rust (tokio, axum), protocole TeamSpeak via
  [tsclientlib](https://github.com/ReSpeak/tsclientlib) (correctifs pour TeamSpeak 5/6 dans
  [`patches/`](patches)), audio yt-dlp → ffmpeg → Opus.
- **Tableau de bord** : Next.js (Pages Router) et Three.js (rendu 3D pixelisé), exporté en
  fichiers statiques par `npm run build`. [`build.rs`](build.rs) intègre `dashboard/out` au
  binaire, qui le sert avec une politique de sécurité stricte. Sans tableau de bord construit, le
  binaire compile quand même et sert une page d'explication.

### Organisation du code

```
src/                 le bot
  main.rs            point d'entrée, ligne de commande, chargement de la configuration
  bot/               connexion TeamSpeak, boucle principale, commandes du chat, présence
  player/            file d'attente, lecture et décodage (yt-dlp → ffmpeg → Opus)
  resolve.rs         liens et recherches → titres (YouTube, YouTube Music, SoundCloud…)
  spotify/           informations Spotify (page d'intégration, lecture visiteur, API facultative)
  apple.rs           informations Apple Music
  lyrics.rs          paroles synchronisées de LRCLIB
  library.rs         bibliothèque de playlists (library.json)
  stats.rs           historique d'écoute et statistiques (history.jsonl)
  reception.rs       repérage d'une sourdine du bot pour une seule personne
  blindtest/         moteur du blind test, extraits, réponses, points, parties enregistrées
  web/               API HTTP, connexion, en-têtes de sécurité et tableau de bord statique (axum)
  access.rs          sessions, rôles et droits du tableau de bord
  login.rs           connexion au tableau de bord par code TeamSpeak
  auth.rs            empreinte du mot de passe (Argon2id)
  config.rs          config.toml et variables d'environnement
  settings.rs        réglages enregistrés depuis le tableau de bord (settings.json)
  panel_config.rs    réglages modifiables depuis le tableau de bord, avec garde-fous
  identity.rs        identité TeamSpeak du bot (identity.json)
  jsonl.rs           fichiers JSON Lines en ajout seul
  text.rs            outils pour le BBCode et le texte
  tslog.rs           renvoie les messages de tsclientlib vers le journal du bot
dashboard/           tableau de bord Next.js (pages/, components/, lib/, styles/)
patches/             crates tsproto / tsproto-types copiées et corrigées
examples/            client TeamSpeak de test utilisé par le scénario de bout en bout
deploy/              service systemd et script de test de bout en bout
docker/              point d'entrée du conteneur
```

### Vérifications

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

cd dashboard
npm ci
npm run typecheck
npm run lint
npm test
npm run build
```

Les tests du tableau de bord lancent directement les fichiers TypeScript avec `node --test`, ce
qui demande Node.js 22.18 ou plus récent.

Scénario de bout en bout : [`deploy/e2e-blindtest.sh`](deploy/e2e-blindtest.sh) démarre un serveur
TeamSpeak 6 dans Docker, crée des morceaux de test avec ffmpeg et pilote le bot avec un client de
test ([`examples/test_client.rs`](examples/test_client.rs)). Son en-tête liste les prérequis et les
variables. Le lancer démarre l'image officielle du serveur TeamSpeak 6 et accepte en votre nom la
licence du serveur TeamSpeak.

## Contribuer

Les contributions sont les bienvenues : voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais). Les
changements notables sont listés dans [CHANGELOG.md](CHANGELOG.md).

## Licence et logiciels tiers

Le projet est publié sous [licence MIT](LICENSE), sauf :

- les crates [`tsproto` et `tsproto-types`](patches) du projet
  [tsclientlib](https://github.com/ReSpeak/tsclientlib), copiées dans le dépôt, qui gardent leur
  licence d'origine (MIT ou Apache-2.0, voir [`patches/`](patches)) ;
- les polices du tableau de bord (Jersey 10, Jersey 20, Jersey 25), sous licence SIL Open Font
  License, voir [`dashboard/public/fonts/`](dashboard/public/fonts).

Voir [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) pour les bibliothèques et outils utilisés
par le bot.
