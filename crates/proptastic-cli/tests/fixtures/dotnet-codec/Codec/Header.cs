// The fuzzing page's header reader in C#, as the Rust and Swift editions' fixtures have it: a bug
// only one shape of input reaches, and two other ways to write its check of the magic bytes.

namespace Codec;

/// <summary>A file's header: how many blocks it holds, and each one's size.</summary>
public readonly record struct Header(byte Blocks, byte BlockSize);

/// <summary>Reads a file's header: CA FE BA BE, a count of blocks, and their size.</summary>
public static class HeaderReader
{
    /// <summary>The bytes every file starts with.</summary>
    private static readonly byte[] Magic = [0xCA, 0xFE, 0xBA, 0xBE];

    /// <summary>The header <paramref name="bytes"/> start with, or null when they don't.</summary>
    public static Header? Read(byte[] bytes)
    {
        if (bytes.Length < 6)
        {
            return null;
        }
        for (var at = 0; at < Magic.Length; at++)
        {
            if (bytes[at] != Magic[at])
            {
                return null;
            }
        }
        var blocks = bytes[4];
        var size = bytes[5];
        return new Header(blocks, (byte)(size / blocks));
    }

    /// <summary>The magic compared byte by byte as <c>sbyte</c>s, signed, where 0xCA is -54.</summary>
    public static byte? BlockSizeSigned(byte[] bytes)
    {
        if (bytes.Length < 6)
        {
            return null;
        }
        sbyte Signed(int at) => unchecked((sbyte)bytes[at]);
        if (Signed(0) != -54 || Signed(1) != -2 || Signed(2) != -70 || Signed(3) != -66)
        {
            return null;
        }
        return (byte)(bytes[5] / bytes[4]);
    }

    /// <summary>The magic read as one <c>uint</c>, and compared at once.</summary>
    public static byte? BlockSizeWhole(byte[] bytes)
    {
        if (bytes.Length < 6)
        {
            return null;
        }
        var magic = (uint)bytes[0] << 24 | (uint)bytes[1] << 16 | (uint)bytes[2] << 8 | bytes[3];
        if (magic != 0xCAFE_BABE)
        {
            return null;
        }
        return (byte)(bytes[5] / bytes[4]);
    }
}
