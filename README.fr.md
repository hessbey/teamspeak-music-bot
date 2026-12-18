<div align="center">

# TeamSpeak Music Bot

**Un bot musical auto-hébergé pour TeamSpeak 6 et TeamSpeak 3 : il joue YouTube, Spotify et Apple
Music dans votre canal, avec un tableau de bord web en pixel art, des playlists, des statistiques
d'écoute et un blind test.**

[![CI](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml/badge.svg)](https://github.com/hessbey/teamspeak-music-bot/actions/workflows/ci.yml)
[![Dernière version](https://img.shields.io/github/v/release/hessbey/teamspeak-music-bot?label=version)](https://github.com/hessbey/teamspeak-music-bot/releases/latest)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-green)](LICENSE)
[![Image Docker](https://img.shields.io/badge/ghcr.io-teamspeak--music--bot-2496ed?logo=docker&logoColor=white)](https://github.com/hessbey/teamspeak-music-bot/pkgs/container/teamspeak-music-bot)
![TeamSpeak 6 | 3](https://img.shields.io/badge/TeamSpeak-6%20%7C%203-2580c3)

[English](README.md) · **Français**

[Installation](#installation) · [Commandes](#commandes) · [Langue](#langue) · [Mise à jour](#mise-à-jour) · [Documentation](#documentation) · [Site web](https://hessbey.github.io/teamspeak-music-bot/)

<img src="docs/images/screenshot-music.jpg" alt="Tableau de bord web de TeamSpeak Music Bot : titre en cours de lecture" width="100%">

</div>

Un lien YouTube, Spotify ou Apple Music dans le chat TeamSpeak, et le bot le joue dans votre
canal. On le pilote depuis le chat ou depuis un tableau de bord web, où chacun se connecte avec un
code que le bot lui envoie dans TeamSpeak. Il tourne sur votre propre machine à partir d'une image
Docker, et tout se règle depuis le tableau de bord. Son pseudo par défaut est WEJDENE ; il se
change dans les réglages.

## Fonctionnalités

- **TeamSpeak 6 et TeamSpeak 3** : il se connecte comme un client normal, sans plugin sur le serveur.
- **[Vidéo dans TeamSpeak 6](docs/video.md)** (expérimental). Regarde YouTube, Twitch, Kick
  ou TikTok avec ton salon sur le partage d'écran du bot, jusqu'en 1080p à 60 images/s.
- **Sources** : YouTube, YouTube Music, Spotify, Apple Music, SoundCloud et tout ce que lit
  [yt-dlp](https://github.com/yt-dlp/yt-dlp) ; titres, albums et playlists.
- **Lecture** : file d'attente, enchaînement sans blanc, volume, mélange, répétition, égalisation du volume en option.
- **Paroles en karaoké** : la ligne chantée suit la musique ; un clic sur une ligne y déplace la lecture.
- **Bibliothèque** : playlists YouTube, Spotify, Apple Music et SoundCloud à rejouer en un clic.
- **Statistiques** : titres les plus joués, activité par jour et par heure, classement des membres.
- **Blind test** : quiz musical sur les playlists de la bibliothèque, réponses tapées sur le site, classement permanent.
- **Tableau de bord en pixel art** : connexion par un code reçu dans TeamSpeak ; le mot de passe reste l'accès administrateur.
- **Automatismes** : pause quand le canal est vide, arrêt après un délai, retour au canal de départ.
- **Discret si besoin** : sans messages dans le chat public, le bot répond en privé.
- **Thème de Noël** : décor de saison facultatif pour tout le tableau de bord.
- **Anglais et français** : le bot et le tableau de bord parlent les deux langues ; chaque visiteur choisit EN ou FR en haut de la page.
- **Auto-hébergé** : image Docker toute prête, sans compte ni clé d'API, sous licence MIT.

## Prérequis

- Une machine allumée en permanence : NAS, mini-PC, Raspberry Pi 4/5 en 64 bits, ou serveur.
- [Docker](https://docs.docker.com/get-docker/) avec Docker Compose v2 (commande
  `docker compose`) et [Git](https://git-scm.com/downloads). Sur certains NAS, les commandes
  `docker` se lancent avec `sudo`.
- Un serveur TeamSpeak 3 ou TeamSpeak 6 que le bot peut rejoindre.

> [!TIP]
> YouTube bloque souvent les serveurs loués (VPS). Le bot fonctionne mieux sur une machine
> installée à domicile (NAS, mini-PC). Si le bot affiche « YouTube refuse ce serveur » ou parle de
> l'option `tools.proxy`, voir
> [YouTube blocks the bot](docs/troubleshooting.md#youtube-blocks-the-bot) (en anglais : option
> proxy `tools.proxy`, cookies, repli SoundCloud).

> [!WARNING]
> Le `docker-compose.yml` par défaut publie le port 8080 sur toutes les interfaces, et les ports
> publiés par Docker contournent les pare-feu comme ufw. Sur une machine joignable depuis
> Internet, restreindre le port avant le premier démarrage : voir
> [Restricting the published port](docs/deployment.md#restricting-the-published-port) (en anglais).

## Installation

**1. Lancer le bot**

```bash
git clone https://github.com/hessbey/teamspeak-music-bot.git
cd teamspeak-music-bot
docker compose up -d
```

L'image toute prête (`ghcr.io/hessbey/teamspeak-music-bot`, Linux x86-64) est téléchargée : rien à compiler.
Sur une machine ARM (Raspberry Pi, beaucoup de NAS), la construire à partir du code source avec
`docker compose up -d --build` (10 à 30 minutes la première fois, plus sur une machine lente).

**2. Récupérer le mot de passe du tableau de bord**

Patienter une à deux minutes après le démarrage (le conteneur met d'abord yt-dlp à jour), puis :

```bash
docker compose logs teamspeak-music-bot | grep "Initial dashboard password"
```

Il est aussi lisible avec `sudo cat data/dashboard-initial-password.txt` tant qu'il n'a pas été
changé.

**3. Connecter le bot à TeamSpeak**

Ouvrir `http://<ip-de-la-machine>:8080` depuis le réseau local de la machine, ou via Tailscale
ou un VPN : depuis une autre adresse, la page affiche « Accès refusé depuis cette adresse ». Sur
un serveur distant, passer par un tunnel SSH (`ssh -L 8080:localhost:8080 <serveur>`, puis ouvrir
`http://localhost:8080`) ; voir [Deployment and security](docs/deployment.md) (en anglais).

Se connecter (le tableau de bord s'affiche en anglais par défaut : le bouton **FR** en haut le
passe en français), puis dans **Réglages** :

- **Serveur TeamSpeak** : adresse du serveur (et son mot de passe s'il en a un), et si besoin le
  canal à rejoindre ;
- **Mot de passe** : remplacer le mot de passe initial ;
- **Chat et commandes › Langue du bot** : choisir « Français » pour que le bot réponde en
  français dans TeamSpeak (une installation antérieure à ce réglage reste en français).

Le bot rejoint le serveur dès l'enregistrement, dans le canal par défaut (ou celui indiqué dans
**Canal à rejoindre**). Rejoindre ce canal, puis écrire dans son chat :

```
!play https://www.youtube.com/watch?v=dQw4w9WgXcQ
```

**4. Choisir les administrateurs**

Par défaut, tout utilisateur TeamSpeak peut utiliser toutes les commandes du chat. Chaque
administrateur envoie `!uid` au bot, puis ses identifiants sont ajoutés dans
**Réglages › Chat et commandes › Administrateurs**. Détails :
[Administrators](docs/configuration.md#administrators) (en anglais).

## Commandes

À écrire dans le chat du canal du bot, ou en message privé au bot (le `!` y est facultatif et un
lien seul est joué directement). Les commandes qui agissent sur la musique demandent d'être dans
le canal du bot.

| Commande | Effet |
|---|---|
| `!play <lien ou recherche>` | Joue, ou ajoute à la file |
| `!live <lien>` · `!livestop` | Lance ou arrête une [vidéo YouTube, Twitch, Kick ou TikTok dans TS6](docs/video.md) (expérimental, à activer) |
| `!skip` | Passe au titre suivant |
| `!dislike` · `!jaimepas` | Retire le titre en cours de la playlist enregistrée d'où il vient, et le passe |
| `!pause` · `!resume` | Met en pause · reprend |
| `!queue` · `!np` | Affiche la file · le titre en cours |
| `!volume [0-100]` | Affiche ou règle le volume (réservé aux administrateurs s'il y en a) |
| `!playlist <n° ou nom>` | Ajoute une playlist enregistrée à la file |
| `!login` · `!connexion` | Envoie un code de connexion au tableau de bord (en message privé uniquement) |
| `!help` | Liste des commandes |

Toutes les commandes, leurs alias français (`!joue`, `!suivant`, `!aide`…) et les règles d'accès :
[docs/commands.md](docs/commands.md) (en anglais).

### Regarder une vidéo dans TeamSpeak 6

La vidéo est désactivée par défaut. Suis le [guide réseau](docs/video.md#enable-the-publisher)
pour publier les ports UDP 50000 à 50031 avec Docker et choisir une adresse accessible aux
spectateurs. Dans **Vidéo**, clique sur **Activer la vidéo**. Tout le salon peut lancer une vidéo et,
sur les vidéos compatibles, mettre en pause ou reprendre la lecture. La personne qui
a lancé la vidéo et les admins peuvent aussi avancer, reculer et arrêter le live.
Si la liste des admins est vide, tout le salon dispose de ces droits.

Colle un lien et clique sur **Lancer le live**, ou tape `!live <lien>` dans le salon.
Ouvre le partage d'écran du bot dans TeamSpeak pour démarrer la lecture. La musique
se met en pause et la file est conservée. Utilise la barre de lecture dans **Vidéo**
ou tape `!livepause`, `!liveresume`, `!liveseek +10`, `!liveseek -10` ou `!liveseek 1:30`.
Tape `!livestop` pour arrêter le live.
**Statistiques › Vidéo** affiche le temps de visionnage par membre. Les
[filtres facultatifs](docs/video.md#optional-filters) pour YouTube et Twitch se trouvent
dans **Vidéo › Réglages avancés**.

## Langue

Le bot et le tableau de bord sont en anglais par défaut et parlent aussi français.

- **Bot** : **Réglages › Chat et commandes › Langue du bot** (**Settings › Chat and commands ›
  Bot language** tant que le tableau de bord est en anglais) choisit la langue de ses réponses et
  annonces dans TeamSpeak (ou `bot.language` dans `config.toml`). Les commandes fonctionnent dans
  les deux langues.
- **Tableau de bord** : chaque visiteur passe de EN à FR avec le bouton en haut de la page ; le
  choix est gardé dans son navigateur. Sans choix, le tableau de bord suit la langue du bot.
- **Installations existantes** : une installation qui a déjà tourné avant ce réglage (un
  `config.toml`, ou un `settings.json` ou `identity.json` dans son dossier de données) reste en
  français ; une nouvelle installation démarre en anglais.

Détails : [Language](docs/configuration.md#language) (en anglais).

## Mise à jour

```bash
git pull
docker compose pull
docker compose up -d
```

Le dossier `data/` est conservé. Sur une machine ARM, ou pour construire l'image à partir du code
source : `git pull` puis `docker compose up -d --build` (`docker compose pull` ne récupère que
l'image x86-64).

## Documentation

La documentation détaillée est en anglais, dans [`docs/`](docs), et aussi en ligne sur le
[site du projet](https://hessbey.github.io/teamspeak-music-bot/) :

- [Chat commands](docs/commands.md) : toutes les commandes et leurs alias, et qui peut les utiliser.
- [Video in TeamSpeak 6](docs/video.md) explique la configuration, les liens acceptés, la qualité et les filtres.
- [Dashboard](docs/dashboard.md) : connexion, droits, playlists, statistiques, temps d'écoute, thème de Noël.
- [Blind test](docs/blind-test.md) : lancer une partie, réponses, points et tableau d'honneur.
- [Configuration](docs/configuration.md) : dossier de données, administrateurs, permissions TeamSpeak, langue, variables d'environnement, fichier de configuration.
- [Deployment and security](docs/deployment.md) : sécurité, publication du port, reverse proxy, installation sans Docker, systemd.
- [Where the music comes from](docs/music-sources.md) : YouTube, Spotify, Apple Music, SoundCloud, paroles, avertissement.
- [Troubleshooting](docs/troubleshooting.md) : YouTube qui bloque le bot et autres problèmes courants.

## Contribuer

Les contributions sont les bienvenues : voir [CONTRIBUTING.md](CONTRIBUTING.md) (en anglais), qui
décrit aussi l'organisation du code et les vérifications. Les changements notables sont listés
dans [CHANGELOG.md](CHANGELOG.md).

## Sécurité

Pour signaler une faille, voir [SECURITY.md](SECURITY.md) (en anglais). Protection du tableau de
bord et exposition sans risque : [Deployment and security](docs/deployment.md).

## Licence et logiciels tiers

Le projet est publié sous [licence MIT](LICENSE), sauf :

- les crates [`tsproto` et `tsproto-types`](patches) du projet
  [tsclientlib](https://github.com/ReSpeak/tsclientlib), copiées dans le dépôt, qui gardent leur
  licence d'origine (MIT ou Apache-2.0, voir [`patches/`](patches)) ;
- les polices du tableau de bord (Jersey 10, Jersey 20, Jersey 25), sous licence SIL Open Font
  License, voir [`dashboard/public/fonts/`](dashboard/public/fonts).

Voir [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) pour les bibliothèques et outils utilisés
par le bot.
