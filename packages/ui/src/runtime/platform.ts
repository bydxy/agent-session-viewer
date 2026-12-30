export type ThemeMode = "system" | "light" | "dark";

type ViewTransitionDocument = Document & {
  startViewTransition?: (update: () => void) => unknown;
};

interface RuntimeOptions {
  theme?: ThemeMode;
  root?: HTMLElement;
  viewTransition?: boolean;
}

const isBrowser = (): boolean => typeof window !== "undefined" && typeof document !== "undefined";

export const isWindowsPlatform = (): boolean => {
  if (!isBrowser()) return false;
  return /Windows/i.test(window.navigator.userAgent) || /Win/i.test(window.navigator.platform);
};

export const measureDevicePixelUnit = (root: HTMLElement = document.documentElement): number => {
  const ratio = window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
  const value = 1 / ratio;
  root.style.setProperty("--asv-dpx", `${value}px`);
  return value;
};

export const measureScrollbarWidth = (root: HTMLElement = document.documentElement): number => {
  const value = Math.max(0, window.innerWidth - root.clientWidth);
  root.style.setProperty("--asv-scrollbar-w", `${value}px`);
  return value;
};

const updatePlatformClass = (root: HTMLElement): void => {
  root.classList.toggle("win", isWindowsPlatform());
};

export const applyTheme = (
  theme: ThemeMode,
  root: HTMLElement = document.documentElement,
  useViewTransition = true,
): void => {
  const update = (): void => {
    root.dataset.theme = theme;
  };
  const transitionDocument = document as unknown as ViewTransitionDocument;
  if (useViewTransition && typeof transitionDocument.startViewTransition === "function") {
    transitionDocument.startViewTransition(update);
    return;
  }
  update();
};

export const setReducedMotion = (reduced: boolean, root: HTMLElement = document.documentElement): void => {
  if (reduced) {
    root.dataset.reducedMotion = "true";
  } else {
    delete root.dataset.reducedMotion;
  }
};

export const installPlatformRuntime = (options: RuntimeOptions = {}): (() => void) => {
  if (!isBrowser()) return () => undefined;
  const root = options.root ?? document.documentElement;
  updatePlatformClass(root);
  measureDevicePixelUnit(root);
  measureScrollbarWidth(root);
  if (options.theme) {
    applyTheme(options.theme, root, options.viewTransition ?? false);
  }

  const updateMeasurements = (): void => {
    measureDevicePixelUnit(root);
    measureScrollbarWidth(root);
  };
  window.addEventListener("resize", updateMeasurements, { passive: true });

  if (typeof window.matchMedia !== "function") {
    return (): void => {
      window.removeEventListener("resize", updateMeasurements);
    };
  }
  let mediaQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  const refreshMediaQuery = (): void => {
    mediaQuery.removeEventListener("change", refreshMediaQuery);
    updateMeasurements();
    mediaQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    mediaQuery.addEventListener("change", refreshMediaQuery);
  };
  mediaQuery.addEventListener("change", refreshMediaQuery);

  return (): void => {
    window.removeEventListener("resize", updateMeasurements);
    mediaQuery.removeEventListener("change", refreshMediaQuery);
  };
};

export const initializePlatformRuntime = installPlatformRuntime;
/** Backwards-compatible alias for callers that only need theme updates. */
export const setTheme = applyTheme;

/** Measures both layout-sensitive runtime values in one pass. */
export const measureRuntimeMetrics = (root: HTMLElement = document.documentElement): void => {
  measureDevicePixelUnit(root);
  measureScrollbarWidth(root);
};
