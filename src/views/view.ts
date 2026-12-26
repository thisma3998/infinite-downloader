export interface View {
  el: HTMLElement;
  /** Appelé à chaque affichage de l'écran. */
  onShow?: () => void;
}
