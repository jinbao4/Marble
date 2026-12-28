const KEY = "marble:folder-pictures";
const SIZE = 300;

function read(): Record<string, string> {
	try {
		const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
		return Object.fromEntries(Object.entries(saved ?? {}).filter((pair): pair is [string, string] => typeof pair[1] === "string" && pair[1].startsWith("data:image/")));
	} catch {
		return {};
	}
}

/** Cuts a picture to a small square, so keeping it takes next to no space. */
async function shrink(file: Blob): Promise<string> {
	const picture = await createImageBitmap(file);
	const side = Math.min(picture.width, picture.height);
	const canvas = document.createElement("canvas");
	canvas.width = canvas.height = SIZE;
	canvas.getContext("2d")!.drawImage(picture, (picture.width - side) / 2, (picture.height - side) / 2, side, side, 0, 0, SIZE, SIZE);
	picture.close();
	return canvas.toDataURL("image/jpeg", 0.85);
}

/** Pictures for library folders. Spotify has none, so they stay on this computer. */
class FolderLook {
	pictures = $state.raw(read());

	#save(pictures: Record<string, string>) {
		localStorage.setItem(KEY, JSON.stringify(pictures));
		this.pictures = pictures;
	}

	async set(uri: string, file: Blob) { this.#save({ ...this.pictures, [uri]: await shrink(file) }); }

	clear(uri: string) {
		const { [uri]: _, ...rest } = this.pictures;
		this.#save(rest);
	}
}

export const folderLook = new FolderLook();
