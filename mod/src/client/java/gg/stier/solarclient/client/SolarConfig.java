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
		}
		return instance;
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
