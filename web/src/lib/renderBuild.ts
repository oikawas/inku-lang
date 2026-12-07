/**
 * The build that drew a work, with the device it ran on (2026-12-07).
 *
 * Each device numbers its builds separately (the Server's web/BUILD_NUMBER,
 * Android's BuildConfig, Apple's CFBundleVersion), so a build number is shown
 * with the device name: `1490 (server)`. A work saved before the device was
 * recorded shows its number alone; a work without either shows nothing.
 */
export function buildWithPlatform(
	platform: string | null | undefined,
	build: string | null | undefined,
): string {
	if (!build) return platform ?? '';
	return platform ? `${build} (${platform})` : build;
}
