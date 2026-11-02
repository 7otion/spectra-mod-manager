const WORKSHOP_ID = /^\d{5,}$/;
const WORKSHOP_PAGE =
	/^(?:https?:\/\/)?steamcommunity\.com\/(?:sharedfiles|workshop)\/filedetails\/?\?(?:[^#]*&)?id=(\d+)/i;
const STEAM_PROTOCOL = /^steam:\/\/url\/CommunityFilePage\/(\d+)/i;
const WORKSHOP_PAGE_URL =
	'https://steamcommunity.com/sharedfiles/filedetails/?id=';

export function workshopPageUrl(id: string): string {
	return `${WORKSHOP_PAGE_URL}${id}`;
}

export function workshopClientUrl(id: string): string {
	return `steam://url/CommunityFilePage/${id}`;
}

export function workshopChangeNotesUrl(id: string): string {
	return `https://steamcommunity.com/sharedfiles/filedetails/changelog/${id}`;
}

export function workshopSearchUrl(appId: number, query: string): string {
	return `https://steamcommunity.com/workshop/browse/?appid=${appId}&searchtext=${encodeURIComponent(query)}`;
}

export function workshopHubUrl(appId: number): string {
	return `https://steamcommunity.com/app/${appId}/workshop/`;
}

export function storePageUrl(appId: number): string {
	return `https://store.steampowered.com/app/${appId}/`;
}

export function parseWorkshopId(text: string): string | null {
	const trimmed = text.trim();
	if (WORKSHOP_ID.test(trimmed)) return trimmed;
	const match = WORKSHOP_PAGE.exec(trimmed) ?? STEAM_PROTOCOL.exec(trimmed);
	return match?.[1] ?? null;
}
