import { expect, vi } from "vitest";

import channelGolden from "../../contracts/read_channel_h1.json";
import type { StudioClient } from "../api/client";
import type { ChannelReadResponse } from "../api/types";

/** Deep-clone the H1 contract golden and relabel it for a channel. */
export function makeChannel(
  channel: string,
  mutate?: (data: ChannelReadResponse) => void,
): ChannelReadResponse {
  const data = JSON.parse(
    JSON.stringify(channelGolden),
  ) as ChannelReadResponse;
  const number = Number.parseInt(channel.replace(/^H/i, ""), 10);
  data.channel = `H${number}`;
  data.channelNumber = number;
  data.blockIndex = number - 1;
  mutate?.(data);
  return data;
}

export interface ScreenClientMocks {
  client: StudioClient;
  connection: ReturnType<typeof vi.fn>;
  diagnostics: ReturnType<typeof vi.fn>;
  overview: ReturnType<typeof vi.fn>;
  readChannel: ReturnType<typeof vi.fn>;
}

/** Build a read-only mock client for screen-level tests. */
export function makeScreenClient(
  readChannelImpl: (
    channel: string,
  ) => ChannelReadResponse | Promise<ChannelReadResponse>,
  overrides: Partial<StudioClient> = {},
): ScreenClientMocks {
  const connection = vi.fn<StudioClient["connection"]>();
  const diagnostics = vi.fn<StudioClient["diagnostics"]>();
  const overview = vi.fn<StudioClient["overview"]>();
  const readChannel = vi.fn<StudioClient["readChannel"]>(async (channel: string) =>
    readChannelImpl(channel),
  );
  const client: StudioClient = {
    connection: connection as StudioClient["connection"],
    diagnostics: diagnostics as StudioClient["diagnostics"],
    overview: overview as StudioClient["overview"],
    readChannel: readChannel as StudioClient["readChannel"],
    ...overrides,
  };
  return { client, connection, diagnostics, overview, readChannel };
}

/** Assert local-draft screens never call write-like or other backend methods. */
export function expectReadOnlyClientUse(mocks: ScreenClientMocks): void {
  expect(mocks.connection).not.toHaveBeenCalled();
  expect(mocks.diagnostics).not.toHaveBeenCalled();
  expect(mocks.overview).not.toHaveBeenCalled();
  for (const call of mocks.readChannel.mock.calls) {
    expect(call[0]).toMatch(/^H([1-9]|10)$/);
  }
}
