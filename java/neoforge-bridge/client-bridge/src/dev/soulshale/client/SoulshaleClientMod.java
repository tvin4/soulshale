package dev.soulshale.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.neoforge.client.event.ClientTickEvent;
import net.neoforged.neoforge.common.NeoForge;

/**
 * Optional manual-test hook: when {@code SOULSHALE_CLIENT_BOOTSTRAP} is set in the environment
 * (or {@code soulshale.client.bootstrap} as a JVM property), the client runs those
 * semicolon-separated chat commands once after joining a world.
 *
 * <p>{@code SOULSHALE_CLIENT_CLICK} (or {@code soulshale.client.click}) may name one right click
 * as {@code x,y,z,face} (optional cursor offsets {@code ,dx,dy,dz}) which is sent through the
 * regular client interaction path 50 ticks after joining. After 100 ticks a screenshot named by
 * {@code SOULSHALE_CLIENT_SCREENSHOT} (or {@code soulshale.client.screenshot}) is saved. All
 * settings are empty by default: ordinary players are unaffected.
 */
@Mod("soulshale_client")
public final class SoulshaleClientMod {
  private static boolean sent;
  private static boolean debug;
  private static boolean clicked;
  private static boolean late;
  private static boolean creative;
  private static boolean dumped;
  private static boolean recipesDumped;
  private static int ticks;
  private static boolean screenshotDone;

  public SoulshaleClientMod(IEventBus modBus) {
    NeoForge.EVENT_BUS.addListener(SoulshaleClientMod::onTick);
  }

  private static String setting(String env, String property) {
    String value = System.getenv(env);
    if (value == null || value.isBlank()) {
      value = System.getProperty(property, "");
    }
    return value == null ? "" : value;
  }

  private static void onTick(ClientTickEvent.Post event) {
    var minecraft = Minecraft.getInstance();
    var player = minecraft.player;
    if (player == null || minecraft.gameMode == null || minecraft.level == null) {
      return;
    }
    if (!sent) {
      String commands = setting("SOULSHALE_CLIENT_BOOTSTRAP", "soulshale.client.bootstrap");
      if (commands.isBlank()) {
        return;
      }
      sent = true;
      for (String command : commands.split(";")) {
        if (!command.isBlank()) {
          player.connection.sendCommand(command.trim());
        }
      }
    }
    if (!debug && ticks == 40) {
      String debugSetting = setting("SOULSHALE_CLIENT_DEBUG", "soulshale.client.debug");
      if (!debugSetting.isBlank() && !debugSetting.equals("0")) {
        debug = true;
        long window = minecraft.getWindow().getWindow();
        minecraft.keyboardHandler.keyPress(window, 292, 0, 1, 0);
        minecraft.keyboardHandler.keyPress(window, 292, 0, 0, 0);
      }
    }
    ticks++;
    if (!recipesDumped && ticks == 90) {
      String ids = setting("SOULSHALE_CLIENT_RECIPES", "soulshale.client.recipes");
      if (!ids.isBlank()) {
        recipesDumped = true;
        try {
          var manager = player.connection.getRecipeManager();
          System.out.println(
              "[soulshale_client] recipes: " + manager.getRecipeIds().count());
          for (String text : ids.split(",")) {
            String id = text.trim();
            if (id.isEmpty()) {
              continue;
            }
            var key = net.minecraft.resources.ResourceLocation.tryParse(id);
            var holder =
                key == null
                    ? java.util.Optional
                        .<net.minecraft.world.item.crafting.RecipeHolder<?>>empty()
                    : manager.byKey(key);
            if (holder.isEmpty()) {
              System.out.println("[soulshale_client] recipe " + id + ": missing");
            } else {
              var stack =
                  holder.get().value().getResultItem(player.level().registryAccess());
              System.out.println(
                  "[soulshale_client] recipe "
                      + id
                      + ": result "
                      + net.minecraft.core.registries.BuiltInRegistries.ITEM.getKey(stack.getItem())
                      + " x"
                      + stack.getCount());
            }
          }
        } catch (RuntimeException e) {
          System.out.println("[soulshale_client] recipes failed: " + e);
        }
      }
    }
    if (!dumped && ticks == 90) {
      String slotSetting = setting("SOULSHALE_CLIENT_DUMP_SLOT", "soulshale.client.dump_slot");
      if (!slotSetting.isBlank()) {
        dumped = true;
        try {
          int slot = Integer.parseInt(slotSetting.trim());
          var stack = player.getInventory().getItem(slot);
          System.out.println(
              "[soulshale_client] dump slot "
                  + slot
                  + ": "
                  + net.minecraft.core.registries.BuiltInRegistries.ITEM.getKey(stack.getItem())
                  + " x"
                  + stack.getCount());
          var container = stack.get(net.minecraft.core.component.DataComponents.CONTAINER);
          if (container != null) {
            for (var nested : container.nonEmptyItems()) {
              System.out.println(
                  "[soulshale_client] dump container item: "
                      + net.minecraft.core.registries.BuiltInRegistries.ITEM.getKey(nested.getItem())
                      + " x"
                      + nested.getCount());
            }
          }
        } catch (RuntimeException e) {
          System.out.println("[soulshale_client] dump failed: " + e);
        }
      }
    }
    if (!late && ticks == 80) {
      String commands = setting("SOULSHALE_CLIENT_BOOTSTRAP_LATE", "soulshale.client.bootstrap.late");
      if (!commands.isBlank()) {
        late = true;
        for (String command : commands.split(";")) {
          if (!command.isBlank()) {
            player.connection.sendCommand(command.trim());
          }
        }
      }
    }
    if (!creative && ticks == 45) {
      String setting = setting("SOULSHALE_CLIENT_CREATIVE", "soulshale.client.creative");
      if (!setting.isBlank()) {
        creative = true;
        String[] parts = setting.split(",");
        try {
          int slot = Integer.parseInt(parts[0].trim());
          var id = net.minecraft.resources.ResourceLocation.tryParse(parts[1].trim());
          int count = parts.length > 2 ? Integer.parseInt(parts[2].trim()) : 1;
          net.minecraft.world.item.Item item = null;
          if (id != null) {
            item = net.minecraft.core.registries.BuiltInRegistries.ITEM.get(id);
          }
          if (item == null || item == net.minecraft.world.item.Items.AIR) {
            System.err.println("[soulshale_client] unknown creative item: " + parts[1]);
          } else {
            player.connection.send(
                new net.minecraft.network.protocol.game.ServerboundSetCreativeModeSlotPacket(
                    slot, new net.minecraft.world.item.ItemStack(item, count)));
          }
        } catch (RuntimeException e) {
          System.err.println("[soulshale_client] bad creative setting: " + setting + " (" + e + ")");
        }
      }
    }
    if (!clicked && ticks == 50) {
      String click = setting("SOULSHALE_CLIENT_CLICK", "soulshale.client.click");
      if (!click.isBlank()) {
        clicked = true;
        String[] parts = click.split(",");
        try {
          int x = Integer.parseInt(parts[0].trim());
          int y = Integer.parseInt(parts[1].trim());
          int z = Integer.parseInt(parts[2].trim());
          Direction face = Direction.byName(parts[3].trim());
          double dx = parts.length > 4 ? Double.parseDouble(parts[4].trim()) : 0.5;
          double dy = parts.length > 5 ? Double.parseDouble(parts[5].trim()) : 0.5;
          double dz = parts.length > 6 ? Double.parseDouble(parts[6].trim()) : 0.5;
          if (face == null) {
            face = Direction.UP;
          }
          BlockPos pos = new BlockPos(x, y, z);
          BlockHitResult hit =
              new BlockHitResult(new Vec3(x + dx, y + dy, z + dz), face, pos, false);
          minecraft.gameMode.useItemOn(player, InteractionHand.MAIN_HAND, hit);
        } catch (RuntimeException e) {
          System.err.println("[soulshale_client] bad click setting: " + click + " (" + e + ")");
        }
      }
    }
    String screenshot = setting("SOULSHALE_CLIENT_SCREENSHOT", "soulshale.client.screenshot");
    if (screenshot.isBlank() || screenshotDone) {
      return;
    }
    if (ticks == 100) {
      screenshotDone = true;
      Screenshot.grab(
          minecraft.gameDirectory,
          screenshot,
          minecraft.getMainRenderTarget(),
          message -> {});
    }
  }
}
