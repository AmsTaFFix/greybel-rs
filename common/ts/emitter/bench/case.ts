export type BenchCase = {
  readonly name: string;

  readonly prepare: () => () => void;
};

export type BenchGroup = {
  readonly name: string;
  readonly cases: readonly BenchCase[];
};
