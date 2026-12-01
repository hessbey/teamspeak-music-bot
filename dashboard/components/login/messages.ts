// Texts of the sign-in page (components/Login.tsx and components/login/*). Pure module: Node tests
// load it through code.ts, so it only imports types.

import type { Catalog } from '../../lib/i18n/core.ts';

const en = {
  // Login.tsx
  tsUnavailable: 'TeamSpeak login is not available.',
  subtitle: 'Dashboard',
  helloPassword: 'Welcome to the tavern! Your password, and the door opens.',
  helloTs: 'Welcome to the tavern! Your TeamSpeak nickname, a code, and the door opens.',
  tabs: 'How to log in',
  tabTs: 'With TeamSpeak',
  tabPassword: 'Password',
  loading: 'The town crier is asking around',
  passwordLabel: 'Administrator password',
  opening: 'Opening…',
  enter: 'Enter',
  // TsLogin.tsx
  typeNickname: 'Type your TeamSpeak nickname.',
  nicknameFirst: 'Type your TeamSpeak nickname first, then choose "I got a code with !login".',
  sendingCode: 'Sending the code…',
  getCode: 'Get a code',
  getCodeIn: (wait: string) => `Get a code (${wait})`,
  gotCode: 'I got a code with !login',
  // NameCombobox.tsx
  nickname: 'Your TeamSpeak nickname',
  connectedPeople: 'Connected people',
  namesUnavailable: 'The bot cannot see who is connected yet.',
  noMatch: 'Nobody connected under that name.',
  // CodeStep.tsx
  codeDigits: (n: number) => `The code has ${n} digits.`,
  exhaustedWeb: 'Three wrong codes: this code is cancelled, request a new one.',
  exhaustedTs: 'Three wrong codes: this code is cancelled. Send !login to the bot to get another one.',
  expired: 'Code expired: request a new code.',
  newCodeSent: 'New code sent! ',
  codeSent: 'The bot sent you a code as a private message in TeamSpeak.',
  typeTsCode: 'Type the code you got with !login.',
  changeNickname: 'Change nickname',
  codeLabel: 'Login code',
  expiredShort: 'Expired',
  expiresIn: (clock: string) => `Expires in ${clock}`,
  checking: 'Checking…',
  waitIn: (wait: string) => `Wait (${wait})`,
  sending: 'Sending…',
  resendIn: (secs: number) => `Resend (${secs} s)`,
  resend: 'Resend the code',
  noCode: 'Code not arriving?',
  /** Help text around the command, then around the bot name. */
  helpBefore: 'Send ',
  helpCommand: '!login',
  helpMiddle: (bot: string) => ` to the bot "${bot}" as a private message in TeamSpeak: it replies with a code valid for 5 minutes.`,
  // code.ts
  /** Added to a bot message that does not give its wait delay. */
  retryIn: (wait: string) => `Try again in ${wait}.`,
};

export type LoginMessages = typeof en;

const fr: LoginMessages = {
  tsUnavailable: "La connexion par TeamSpeak n'est pas disponible.",
  subtitle: 'Tableau de bord',
  helloPassword: "Bienvenue à la taverne ! Ton mot de passe, et la porte s'ouvre.",
  helloTs: "Bienvenue à la taverne ! Ton pseudo TeamSpeak, un code, et la porte s'ouvre.",
  tabs: 'Façon de se connecter',
  tabTs: 'Par TeamSpeak',
  tabPassword: 'Mot de passe',
  loading: 'Le crieur se renseigne',
  passwordLabel: 'Mot de passe administrateur',
  opening: 'Ouverture…',
  enter: 'Entrer',
  typeNickname: 'Tape ton pseudo TeamSpeak.',
  nicknameFirst: "Tape d'abord ton pseudo TeamSpeak, puis choisis « J'ai reçu un code par !connexion ».",
  sendingCode: 'Envoi du code…',
  getCode: 'Recevoir un code',
  getCodeIn: (wait) => `Recevoir un code (${wait})`,
  gotCode: "J'ai reçu un code par !connexion",
  nickname: 'Ton pseudo TeamSpeak',
  connectedPeople: 'Personnes connectées',
  namesUnavailable: 'Le bot ne voit pas encore les personnes connectées.',
  noMatch: 'Personne de connecté sous ce nom.',
  codeDigits: (n) => `Le code a ${n} chiffres.`,
  exhaustedWeb: 'Trois codes faux : ce code est annulé, demande-en un nouveau.',
  exhaustedTs: 'Trois codes faux : ce code est annulé. Tape !connexion au bot pour en recevoir un autre.',
  expired: 'Code expiré : demande un nouveau code.',
  newCodeSent: 'Nouveau code envoyé ! ',
  codeSent: "Le bot t'a envoyé un code en message privé dans TeamSpeak.",
  typeTsCode: 'Tape le code reçu avec !connexion.',
  changeNickname: 'Changer de pseudo',
  codeLabel: 'Code de connexion',
  expiredShort: 'Expiré',
  expiresIn: (clock) => `Expire dans ${clock}`,
  checking: 'Vérification…',
  waitIn: (wait) => `Patiente (${wait})`,
  sending: 'Envoi…',
  resendIn: (secs) => `Renvoyer (${secs} s)`,
  resend: 'Renvoyer le code',
  noCode: "Le code n'arrive pas ?",
  helpBefore: 'Envoie ',
  helpCommand: '!connexion',
  helpMiddle: (bot) => ` au bot « ${bot} » en message privé dans TeamSpeak : il te répond avec un code valable 5 minutes.`,
  retryIn: (wait) => `Réessaie dans ${wait}.`,
};

export const messages: Catalog<LoginMessages> = { en, fr };
