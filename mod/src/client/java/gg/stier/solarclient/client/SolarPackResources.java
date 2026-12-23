package gg.stier.solarclient.client;

import java.io.InputStream;
import java.nio.file.Path;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.PackLocationInfo;
import net.minecraft.server.packs.PackResources;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.PathPackResources;
import net.minecraft.server.packs.resources.IoSupplier;
import org.jspecify.annotations.Nullable;

/** The mod's own assets as a resource pack; the title panorama only shows up while it is switched on. */
public class SolarPackResources extends PathPackResources {
	private static final String PANORAMA = "textures/gui/title/background/";

	public SolarPackResources(PackLocationInfo location, Path root) {
		super(location, root);
	}

	private static boolean hidden(String path) {
		return !SolarConfig.get().panorama && path.startsWith(PANORAMA);
	}

	@Override
	public @Nullable IoSupplier<InputStream> getResource(PackType type, Identifier location) {
		if ("minecraft".equals(location.getNamespace()) && hidden(location.getPath())) return null;
		return super.getResource(type, location);
	}

	@Override
	public void listResources(PackType type, String namespace, String directory, PackResources.ResourceOutput output) {
		super.listResources(type, namespace, directory, (id, supplier) -> {
			if ("minecraft".equals(id.getNamespace()) && hidden(id.getPath())) return;
			output.accept(id, supplier);
		});
	}
}
