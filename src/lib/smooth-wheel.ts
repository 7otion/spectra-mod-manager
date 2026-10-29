const LINE_PX = 40;
const FRAME_MS = 1000 / 60;
const SMOOTHING = 0.2;

export class SmoothWheel {
	readonly #element: HTMLElement;
	#target = 0;
	#position = 0;
	#written = 0;
	#frame = 0;
	#lastTime = 0;

	constructor(element: HTMLElement) {
		this.#element = element;
	}

	attach(): () => void {
		const onWheel = (event: WheelEvent) => this.onWheel(event);
		this.#element.addEventListener('wheel', onWheel, { passive: false });
		return () => {
			this.#element.removeEventListener('wheel', onWheel);
			this.stop();
		};
	}

	private onWheel(event: WheelEvent): void {
		if (
			event.ctrlKey ||
			event.shiftKey ||
			Math.abs(event.deltaX) > Math.abs(event.deltaY)
		)
			return;
		event.preventDefault();
		const element = this.#element;
		if (!this.#frame) {
			this.#position = element.scrollTop;
			this.#target = element.scrollTop;
			this.#written = element.scrollTop;
		}
		const max = element.scrollHeight - element.clientHeight;
		this.#target = Math.min(
			max,
			Math.max(0, this.#target + this.deltaOf(event))
		);
		if (this.#frame) return;
		this.#lastTime = performance.now();
		this.#frame = requestAnimationFrame((time) => this.step(time));
	}

	private step(time: number): void {
		const element = this.#element;
		if (Math.abs(element.scrollTop - this.#written) > 1) {
			this.#frame = 0;
			return;
		}
		const elapsed = time - this.#lastTime;
		this.#lastTime = time;
		const factor = 1 - Math.pow(1 - SMOOTHING, elapsed / FRAME_MS);
		const pixel = 1 / (window.devicePixelRatio || 1);
		const remaining = this.#target - this.#position;
		const stride = Math.max(Math.abs(remaining) * factor, pixel);
		this.#position =
			stride >= Math.abs(remaining)
				? this.#target
				: this.#position + Math.sign(remaining) * stride;
		element.scrollTop = Math.round(this.#position / pixel) * pixel;
		this.#written = element.scrollTop;
		this.#frame =
			this.#position === this.#target
				? 0
				: requestAnimationFrame((next) => this.step(next));
	}

	private stop(): void {
		cancelAnimationFrame(this.#frame);
		this.#frame = 0;
	}

	private deltaOf(event: WheelEvent): number {
		if (event.deltaMode === WheelEvent.DOM_DELTA_LINE)
			return event.deltaY * LINE_PX;
		if (event.deltaMode === WheelEvent.DOM_DELTA_PAGE)
			return event.deltaY * this.#element.clientHeight;
		return event.deltaY;
	}
}
