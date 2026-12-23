package gg.stier.solarclient.client.mixin;

import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.stream.Stream;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.network.chat.Component;
import net.minecraft.server.packs.PackLocationInfo;
import net.minecraft.server.packs.PackResources;
import net.minecraft.server.packs.PackSelectionConfig;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.PackMetadataResources;
import net.minecraft.server.packs.PathPackResources;
import net.minecraft.server.packs.repository.Pack;
import net.minecraft.server.packs.repository.PackRepository;
import net.minecraft.server.packs.repository.PackSource;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Fabric Loader alone does not expose a mod's assets to the game (that is Fabric API's job), so the
 * mod adds its own jar as a built-in, always-on resource pack.
 */
@Mixin(PackRepository.class)
public abstract class PackRepositoryMixin {
	@Inject(method = "discoverAvailable", at = @At("RETURN"), cancellable = true)
	private void solarclient$addPack(CallbackInfoReturnable<Map<String, Pack>> cir) {
		try {
			Path root = FabricLoader.getInstance().getModContainer("solarclient").orElseThrow().getRootPaths().get(0);
			PackLocationInfo info = new PackLocationInfo("solarclient", Component.literal("Solar Client"), PackSource.BUILT_IN, Optional.empty());
			Pack.ResourcesSupplier supplier = new Pack.ResourcesSupplier() {
				@Override
				public PackMetadataResources openMetadata(PackLocationInfo location) {
					return new PathPackResources(location, root);
				}

				@Override
				public Stream<PackResources> openResources(PackLocationInfo location, Pack.Metadata metadata) {
					return Stream.of(new gg.stier.solarclient.client.SolarPackResources(location, root));
				}
			};
			Pack pack = Pack.readMetaAndCreate(info, supplier, PackType.CLIENT_RESOURCES, new PackSelectionConfig(true, Pack.Position.TOP, true));
			if (pack == null) return;
			Map<String, Pack> all = new HashMap<>(cir.getReturnValue());
			all.put(pack.getId(), pack);
			cir.setReturnValue(Map.copyOf(all));
		} catch (Throwable t) {
			// the game must start even if this does not work
		}
	}
}
