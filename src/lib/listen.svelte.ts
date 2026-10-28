import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export function listenWhileAlive<T>(
	event: string,
	handler: (payload: T) => void
): void {
	subscribeWhileAlive(() =>
		listen<T>(event, (received) => handler(received.payload))
	);
}

export function subscribeWhileAlive(
	subscribe: () => Promise<UnlistenFn>
): void {
	$effect(() => {
		const unlisten = subscribe();
		return () => void unlisten.then((off) => off());
	});
}
