package gg.stier.solarclient.agent;

import java.io.File;
import java.lang.instrument.Instrumentation;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Solar Client's JVM agent. Runs before the game's main class and hands the built-in mod jar to
 * Fabric Loader (through its fabric.addMods property) so the mod loads without being copied into
 * the instance's mods folder. Anything unexpected is ignored: the game must still start.
 */
public final class SolarAgent {
	private SolarAgent() {}

	public static void premain(String modJar, Instrumentation inst) {
		try {
			if (modJar == null || modJar.isBlank()) return;
			Path jar = Path.of(modJar.trim());
			if (!Files.isRegularFile(jar)) return;
			String current = System.getProperty("fabric.addMods");
			String add = jar.toAbsolutePath().toString();
			System.setProperty("fabric.addMods", current == null || current.isBlank() ? add : current + File.pathSeparator + add);
		} catch (Throwable ignored) {
			// never break the launch
		}
	}
}
