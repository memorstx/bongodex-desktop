/** Copy by language. English is the default; each new language needs the same keys. */
export const text = {
  en: {
    product: "desktop",
    welcome: {
      title: "Bring your Bongo Cat to bongodex",
      body: "Connect the game on your PC with your bongodex account. It takes less than a minute.",
      start: "Get started",
      note: "By continuing, you agree that the app collects data about how you use Bongo Cat to improve your experience and personalize your profile.",
      more: "See what data we collect",
    },
    other: {
      title: "You're using another Steam account",
      body: (name) =>
        `We paused ${name ?? "your other account"} so your data doesn't mix. Connect this account to record it separately. Sign in with it in your browser too.`,
      start: "Connect this account",
      signUp: "No bongodex account yet? It's created when you sign in with Steam.",
      back: "When you go back to the other account, it continues on its own.",
    },
    link: {
      title: "Connect your account",
      body: "In your browser, sign in with Steam, check that you see this code and select Connect.",
      waiting: "Waiting for you to connect in the browser…",
      renewed: "The previous code expired. This is the new one.",
      manual: "If the page didn't open, go to bongodex.com/desktop/link and type the code.",
      notInvited: "If it says that the beta is invite-only, check the account you're signed in to.",
      beta: "During the beta, the creator of bongodex can see your app data to check that everything works.",
      again: "Open page again",
      copy: "Copy link",
      copied: "Link copied",
      renew: "Get a new code",
      cancel: "Cancel",
      expired: "The code expired. Get a new one to continue.",
    },
    wrong: {
      title: "That's a different account",
      body: (name) =>
        `Your browser is signed in ${name ? `as ${name}` : "with another account"}, but Steam on this PC uses a different one. We didn't connect it.`,
      hint: "On the page, select Use another account and sign in with the one you have open in Steam.",
      retry: "Try again",
    },
    done: {
      title: (name) => (name ? `All set, ${name}!` : "All set!"),
      found: "This is your cat right now:",
      missing: "Open Bongo Cat whenever you like. The app will detect it on its own.",
      tray: "The app opens with Windows and stays next to the clock, out of your way.",
      finish: "Finish",
    },
    settings: {
      connected: (name) => (name ? `Connected as ${name}` : "Connected to bongodex"),
      body: "Everything is ready. You can close this window and keep playing.",
      startupOff: "The app doesn't open with Windows, so it only records after you open it.",
      startup: "Open with Windows",
      unlink: "Disconnect",
      hint: "Your Bongo Cat items and your bongodex account won't change.",
      privacy: "Privacy",
      version: (version) => `Version ${version}`,
    },
    errors: {
      busy: "There are too many attempts right now. Try again in a few minutes.",
      unavailable: "We couldn't reach bongodex. Check your connection and try again.",
      startup: "Windows didn't allow it. Turn it on in Windows Settings, under Apps > Startup.",
      notLinked: "The app is no longer connected.",
      privacy: "We couldn't open your browser. You can read it at bongodex.com/privacy/desktop.",
      browser: "We couldn't open your browser. Copy the link and open it yourself.",
    },
  },
};
