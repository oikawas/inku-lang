import { createApiFetch, type ApiFetch } from './api-fetch';

/**
 * The page's own apiFetch, for parts that are not handed one.
 *
 * The page registers the apiFetch that sends the author back to sign-in on a
 * 401 (a sign-out in another tab, an expired session). A component or queue
 * that fetched on its own never noticed and kept showing a signed-in page
 * (11-28 review B2). Until the page registers one, a plain apiFetch answers.
 */
let current: ApiFetch = createApiFetch();

export function registerPageApiFetch(fetch: ApiFetch): void {
	current = fetch;
}

export const pageApiFetch: ApiFetch = (path, init) => current(path, init);
