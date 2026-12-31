namespace MonoFixtures.Fixtures;

internal sealed class SplitMix(ulong seed)
{
    private ulong _state = seed;

    public ulong Next()
    {
        _state += 0x9E3779B97F4A7C15;
        ulong mixedValue = _state;
        mixedValue = (mixedValue ^ (mixedValue >> 30)) * 0xBF58476D1CE4E5B9;
        mixedValue = (mixedValue ^ (mixedValue >> 27)) * 0x94D049BB133111EB;
        return mixedValue ^ (mixedValue >> 31);
    }

    public int NextInt(int upperBound) => (int)(Next() % (ulong)upperBound);

    public double NextDigits(int count)
    {
        ulong value = 0;
        for (int i = 0; i < count; i++)
        {
            value = value * 10 + (ulong)NextInt(10);
        }
        return value;
    }

    public double ApplyRandomSign(double value) => NextInt(2) == 0 ? value : -value;
}
