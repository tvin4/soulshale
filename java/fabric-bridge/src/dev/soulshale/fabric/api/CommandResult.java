package dev.soulshale.fabric.api;

/** What a Fabric mod command does: a reply to its sender, a broadcast, or a failure. */
public final class CommandResult {
  private final boolean ok;
  private final String message;
  private final String broadcast;

  private CommandResult(boolean ok, String message, String broadcast) {
    this.ok = ok;
    this.message = message;
    this.broadcast = broadcast;
  }

  /** Replies to the command's sender. */
  public static CommandResult reply(String message) {
    return new CommandResult(true, message, null);
  }

  /** Replies to the sender and broadcasts {@code broadcast} to every player. */
  public static CommandResult replyAndBroadcast(String message, String broadcast) {
    return new CommandResult(true, message, broadcast);
  }

  /** Broadcasts to every player, with a copy to the sender. */
  public static CommandResult broadcast(String broadcast) {
    return new CommandResult(true, broadcast, broadcast);
  }

  /** Fails the command with a message for its sender. */
  public static CommandResult fail(String error) {
    return new CommandResult(false, error, null);
  }

  public boolean isOk() {
    return ok;
  }

  public String getMessage() {
    return message;
  }

  public String getBroadcast() {
    return broadcast;
  }
}
