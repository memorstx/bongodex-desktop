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
    link: {
      title: "Connect your account",
      body: "Your browser opened bongodex.com. Sign in with Steam and check that you see this code:",
      waiting: "Waiting for you to confirm in the browser…",
      beta: "During the beta, the creator of bongodex can see your app data to check that everything works.",
      again: "Open the page again",
      expired: "The code expired. Get a new one to continue.",
      renew: "Get a new code",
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
      unlink: "Disconnect",
      hint: "Your Bongo Cat items and your bongodex account won't change.",
      privacy: "Privacy",
      version: (version) => `Version ${version}`,
    },
    errors: {
      busy: "There are too many attempts right now. Try again in a few minutes.",
      unavailable: "We couldn't reach bongodex. Check your connection and try again.",
      notLinked: "The app is no longer connected.",
    },
  },
};
