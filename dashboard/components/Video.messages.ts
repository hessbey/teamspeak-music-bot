import type { Catalog } from '@/lib/i18n';

const en = {
  title: 'Video', subtitle: 'Share a YouTube video or a Twitch stream in your TeamSpeak 6 channel.',
  offline: 'Offline', idle: 'Ready', disabled: 'Video off', preparing: 'Preparing', waiting: 'Waiting for viewers', live: 'Live',
  url: 'YouTube or Twitch link', start: 'Start stream', stop: 'Stop stream', enable: 'Enable video',
  failed: 'Stream interrupted. Check the link, the network and the bot logs.',
  join: 'Open the screen share in TeamSpeak. Playback begins when the first viewer joins.',
  access: 'A channel administrator can start a stream here.', off: 'Enable video and save before starting a stream.',
  viewers: 'Viewers', output: 'Video output', fps: 'fps', max: 'Viewer limit', timeout: 'Stop when empty (seconds)',
  resolution: 'Resolution', frameRate: 'Frame rate', bitrate: 'Target bitrate (kbit/s)', codec: 'Video codec',
  auto: 'Automatic', adaptive: 'Adaptive bitrate', adaptiveHint: 'Reduce the bitrate when viewers report packet loss. Viewers using the same codec share the bitrate.',
  hardware: 'Use the GPU when available', hardwareHint: 'Tries VAAPI and falls back to the CPU if needed.',
  network: 'Access and network', address: 'Address shared with viewers', local: 'Host interfaces', manual: 'Manual IPv4', public: 'Detect public IPv4',
  ip: 'Bot host IPv4 address', publicHint: 'At each start, the bot checks its public address with ipify and shares it with viewers.',
  ports: 'With Docker, publish UDP ports 50000–50031. Behind a router, forward the same ports for Internet viewers.',
  save: 'Save changes', saving: 'Saving…', saved: 'Video settings saved.', dirty: 'Save changes before starting.',
  next: 'Settings apply to the next stream. Disabling video stops the current one.',
  automatic: 'Enter 0 for automatic selection', forced: 'A fixed codec may exclude some viewers.',
  help: 'Only share content you have permission to broadcast.', loading: 'Loading video settings…', retry: 'Retry',
  confirm: 'Disable video and stop this stream?', error: 'Could not complete this action.',
};
export type VideoMessages = typeof en;
const fr: VideoMessages = {
  title: 'Vidéo', subtitle: 'Partage une vidéo YouTube ou un live Twitch dans ton salon TeamSpeak 6.',
  offline: 'Hors ligne', idle: 'Prêt', disabled: 'Vidéo désactivée', preparing: 'Préparation', waiting: 'En attente de spectateurs', live: 'En direct',
  url: 'Lien YouTube ou Twitch', start: 'Lancer le live', stop: 'Arrêter le live', enable: 'Activer la vidéo',
  failed: 'Live interrompu. Vérifie le lien, le réseau et les journaux du bot.',
  join: 'Ouvre le partage d’écran dans TeamSpeak. La lecture démarre dès que le premier spectateur rejoint le live.',
  access: 'Un administrateur présent dans le salon peut lancer un live ici.', off: 'Active la vidéo et enregistre avant de lancer un live.',
  viewers: 'Spectateurs', output: 'Qualité vidéo', fps: 'i/s', max: 'Nombre maximal de spectateurs', timeout: 'Arrêt sans spectateur (secondes)',
  resolution: 'Résolution', frameRate: 'Images par seconde', bitrate: 'Débit cible (kbit/s)', codec: 'Codec vidéo',
  auto: 'Automatique', adaptive: 'Débit adaptatif', adaptiveHint: 'Le débit baisse en cas de pertes de paquets. Les spectateurs qui utilisent le même codec partagent ce débit.',
  hardware: 'Utiliser le GPU si disponible', hardwareHint: 'Le bot essaie VAAPI puis utilise le processeur si nécessaire.',
  network: 'Accès et réseau', address: 'Adresse annoncée aux spectateurs', local: 'Interfaces de la machine', manual: 'IPv4 manuelle', public: 'Détecter mon IPv4 publique',
  ip: 'IPv4 de la machine du bot', publicHint: 'Au début de chaque live, le bot demande son adresse publique à ipify et la communique aux spectateurs.',
  ports: 'Avec Docker, publie les ports UDP 50000 à 50031. Derrière un routeur, redirige ces mêmes ports pour les spectateurs sur Internet.',
  save: 'Enregistrer', saving: 'Enregistrement…', saved: 'Réglages vidéo enregistrés.', dirty: 'Enregistre les modifications avant de lancer le live.',
  next: 'Les réglages s’appliquent au prochain live. Désactiver la vidéo arrête le live en cours.',
  automatic: 'Saisis 0 pour le mode automatique', forced: 'Forcer un codec peut exclure certains spectateurs.',
  help: 'Partage uniquement les contenus que tu as le droit de diffuser.', loading: 'Chargement des réglages vidéo…', retry: 'Réessayer',
  confirm: 'Désactiver la vidéo et arrêter ce live ?', error: 'Cette action a échoué.',
};
export const messages: Catalog<VideoMessages> = { en, fr };
