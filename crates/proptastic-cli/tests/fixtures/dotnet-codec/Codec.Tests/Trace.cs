using System;
using System.IO;

namespace Codec.Tests;

/// <summary>
/// The file <c>CODEC_TRACE</c> names, when there is one, each input a hex line: in the test
/// project, which proptastic-cover never rewrites, so a search's coverage never counts it.
/// </summary>
internal static class Trace
{
    private static readonly StreamWriter? File = Environment.GetEnvironmentVariable("CODEC_TRACE") is { Length: > 0 } path
        ? new StreamWriter(path) { AutoFlush = true }
        : null;

    /// <summary>Writes <paramref name="bytes"/> to the trace, one hex line, when there is one.</summary>
    internal static void Traced(byte[] bytes)
    {
        if (File is { } file)
        {
            lock (file)
            {
                file.WriteLine(Convert.ToHexStringLower(bytes));
            }
        }
    }
}
