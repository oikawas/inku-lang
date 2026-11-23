/** Two touch taps close in time and place used to return from the embedded view to 2D. */
export class DoubleTap {
  private last: { t: number; x: number; y: number } | null = null;
  private within: number; private reach: number;
  constructor(within = 350, reach = 40) { this.within = within; this.reach = reach; }
  /** A tap ended here. True when it completes a double tap. */
  tap(t: number, x: number, y: number): boolean {
    const last = this.last;
    if (last && t - last.t <= this.within && Math.hypot(x - last.x, y - last.y) <= this.reach) { this.last = null; return true; }
    this.last = { t, x, y }; return false;
  }
  clear() { this.last = null; }
}
