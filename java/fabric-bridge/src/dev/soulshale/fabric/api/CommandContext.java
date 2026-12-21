package dev.soulshale.fabric.api;

/** The arguments and sender of a Fabric mod command on the Soulshale server. */
public final class CommandContext {
  private final String name;
  private final java.util.List<String> args;
  private final String senderName;
  private final String senderUuid;
  private final boolean player;

  public CommandContext(
      String name,
      java.util.List<String> args,
      String senderName,
      String senderUuid,
      boolean player) {
    this.name = name;
    this.args = java.util.List.copyOf(args);
    this.senderName = senderName;
    this.senderUuid = senderUuid;
    this.player = player;
  }

  /** The command name without slash. */
  public String getName() {
    return name;
  }

  /** The words after the command name. */
  public java.util.List<String> getArgs() {
    return args;
  }

  /** The arguments joined by single spaces (empty without arguments). */
  public String getArgLine() {
    return String.join(" ", args);
  }

  public String getSenderName() {
    return senderName;
  }

  public String getSenderUuid() {
    return senderUuid == null ? "" : senderUuid;
  }

  /** Whether a player ran the command (false for console, command blocks and functions). */
  public boolean isPlayer() {
    return player;
  }
}
