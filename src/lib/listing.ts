export interface Listing<T> {
  items: T[];
  loading: boolean;
  error: string;
}

export const emptyListing = <T>(): Listing<T> => ({ items: [], loading: false, error: "" });
