package gg.stier.solarclient.client;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import net.fabricmc.loader.api.FabricLoader;

/** Solar Client's in-game settings: HUD positions and feature switches, saved in config/solarclient.json. */
public final class SolarConfig {
	private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

	public boolean hud = true;
	public boolean fps = true;
	public boolean coords = true;
	public boolean ping = true;
	public boolean state = true;
	/** Colour the FPS and ping text by how good they are (white, yellow, red). */
	public boolean fpsColor = true;
	public boolean pingColor = true;
	/** Per-element backdrop switches by element key; missing means the element's default. */
	public Map<String, Boolean> backdrops = new HashMap<>();
	/** Per-element size multiplier (0.5 to 2.0). */
	public Map<String, Float> scales = new HashMap<>();
	/** Per-element text shadow switches; missing means on. */
	public Map<String, Boolean> shadows = new HashMap<>();
	/** Per-element backdrop opacity, 0 to 1. */
	public Map<String, Float> opacities = new HashMap<>();
	/** Solar Client's title-screen panorama (needs a resource reload to change). */
	public boolean panorama = true;
	/** Solar Client's main-menu changes: logo, glass buttons, no splash, blur. */
	public boolean menu = true;
	/** element key -> {dx, dy} offset from its normal place, in GUI units */
	public Map<String, int[]> offsets = new HashMap<>();

	private static SolarConfig instance;

	private SolarConfig() {}

	private static Path file() {
		return FabricLoader.getInstance().getConfigDir().resolve("solarclient.json");
	}

	public static SolarConfig get() {
		if (instance == null) {
			SolarConfig loaded = null;
			try {
				if (Files.isRegularFile(file())) loaded = GSON.fromJson(Files.readString(file()), SolarConfig.class);
			} catch (Exception ignored) {
			}
			instance = loaded != null ? loaded : new SolarConfig();
			if (instance.offsets == null) instance.offsets = new HashMap<>();
			if (instance.backdrops == null) instance.backdrops = new HashMap<>();
			if (instance.scales == null) instance.scales = new HashMap<>();
			if (instance.shadows == null) instance.shadows = new HashMap<>();
			if (instance.opacities == null) instance.opacities = new HashMap<>();
		}
		return instance;
	}

	public boolean backdropOn(String key) {
		Boolean b = backdrops == null ? null : backdrops.get(key);
		return b != null ? b : !key.equals("state"); // the movement state has no backdrop unless asked for
	}

	public void setBackdrop(String key, boolean on) {
		if (backdrops == null) backdrops = new HashMap<>();
		backdrops.put(key, on);
	}

	public float opacity(String key) {
		Float f = opacities == null ? null : opacities.get(key);
		return f == null ? 0.55F : Math.max(0F, Math.min(1F, f));
	}

	public void setOpacity(String key, float v) {
		if (opacities == null) opacities = new HashMap<>();
		opacities.put(key, Math.max(0F, Math.min(1F, v)));
	}

	public boolean shadowOn(String key) {
		Boolean b = shadows == null ? null : shadows.get(key);
		return b == null || b;
	}

	public void setShadow(String key, boolean on) {
		if (shadows == null) shadows = new HashMap<>();
		shadows.put(key, on);
	}

	public float scale(String key) {
		Float f = scales == null ? null : scales.get(key);
		return f == null ? 1.0F : Math.max(0.5F, Math.min(2.0F, f));
	}

	public void setScale(String key, float v) {
		if (scales == null) scales = new HashMap<>();
		scales.put(key, Math.max(0.5F, Math.min(2.0F, v)));
	}

	public int[] offset(String key) {
		return offsets.computeIfAbsent(key, k -> new int[2]);
	}

	public void save() {
		try {
			Files.createDirectories(file().getParent());
			Files.writeString(file(), GSON.toJson(this));
		} catch (IOException ignored) {
		}
	}
}
